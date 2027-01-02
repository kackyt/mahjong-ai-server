"""固定シードで打ち手を差し替え、元のJSONと分母別に集計した比較を残す。"""
import argparse
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def aggregate(rows):
    # rows は (対局結果, 比較対象の席番号)。対照卓の全席を独立した対局とみなさない。
    pairs = [(d, d['players'][i]) for d, i in rows]
    rounds = sum(d['rounds'] for d, _ in pairs)
    draws = sum(d['draws'] for d, _ in pairs)
    wins = sum(p['wins'] for _, p in pairs)
    games = sum(d['games'] for d, _ in pairs)
    result = dict(rounds=rounds, draws=draws, wins=wins, seat_games=games)

    def weighted(key, weight, total):
        result[key] = math.fsum(p[key] * weight(d, p) for d, p in pairs) / total if total else None

    for key in ['win_rate', 'points_per_round', 'riichi_rate']:
        weighted(key, lambda d, p: d['rounds'], rounds)
    for key in ['average_win_turn', 'average_win_points']:
        weighted(key, lambda d, p: p['wins'], wins)
    weighted('tenpai_on_draw_rate', lambda d, p: d['draws'], draws)
    yaku = {}
    for _, player in pairs:
        for name, item in player['yaku'].items():
            yaku[name] = yaku.get(name, 0) + item['count']
    result['yaku'] = {k: {'count': n, 'rate': n / wins if wins else None}
                      for k, n in sorted(yaku.items(), key=lambda x: -x[1])}
    if pairs[0][0]['mode'] == '4p':
        for key in ['call_rate', 'deal_in_rate', 'net_per_round']:
            weighted(key, lambda d, p: d['rounds'], rounds)
        for key in ['average_rank', 'average_final_score']:
            weighted(key, lambda d, p: d['games'], games)
        ranks = [sum(p['ranks'][i] for _, p in pairs) for i in range(4)]
        result.update(ranks=ranks, first_rate=ranks[0] / games, last_rate=ranks[3] / games)
    return result


def compare(target, reference):
    a, b = aggregate(target), aggregate(reference)
    delta = {}
    for key, value in a.items():
        if key in ('rounds', 'draws', 'wins', 'seat_games', 'ranks', 'yaku'):
            continue
        percent = key.endswith('_rate')
        diff = None if value is None or b[key] is None else (value - b[key]) * (100 if percent else 1)
        delta[key + ('_pp' if percent else '')] = round(diff, 5) if diff is not None else None
    return {'target': a, 'reference': b, 'delta': delta}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--target', default='type4')
    parser.add_argument('--reference', default='baseline')
    parser.add_argument('--seed', type=int, default=0)
    parser.add_argument('--solo', type=int, default=2, help='各AIの一人打ち局数（0で省略）')
    parser.add_argument('--hanchan', type=int, default=4, help='対象AIの半荘数（4の倍数）')
    parser.add_argument('--wall', choices=['duplicate', 'shared'], default='duplicate')
    args = parser.parse_args()
    if args.target == args.reference or any(not s.isascii() or not s.replace('-', '').isalnum()
                                            or s.startswith('-') for s in (args.target, args.reference)):
        parser.error('CLIで使える異なる2つのAI名を指定してください')
    n = args.hanchan // 4
    if args.hanchan % 4 or n < 1 or args.solo < 0 or max(n, args.solo) >= 2**32:
        parser.error('一人打ちは0以上の局数、対象AIの半荘数は正の4の倍数で指定してください')
    if args.seed < 0 or args.seed + max(n, args.solo) > 2**64:
        parser.error('シードがu64の範囲外です')
    if not Path('simulator/Cargo.toml').is_file():
        parser.error('リポジトリのルートで実行してください')
    build = subprocess.run(['cargo', 'build', '--release', '--locked', '-p', 'simulator',
                            '--bin', 'simulator', '--message-format=json-render-diagnostics'],
                           check=True, stdout=subprocess.PIPE, encoding='utf-8')
    binary = next(e['executable'] for e in map(json.loads, build.stdout.splitlines())
                  if e.get('executable') and e['target']['name'] == 'simulator')
    root = Path('target/mahjong-ai-analysis')
    root.mkdir(exist_ok=True, parents=True)
    out = Path(tempfile.mkdtemp(dir=root, prefix=f'{args.target}-{args.seed}-'))
    print(f'保存先: {out}', file=sys.stderr, flush=True)
    runs = []

    def save(name, data):
        (out / name).write_text(json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False) + '\n',
                                encoding='utf-8')

    def run(name, ais):
        solo = len(ais) == 1
        mode, count = ('1p', args.solo) if solo else ('4p', n)
        cmd = [binary, '--mode', mode, '--games', str(count), '--seed', str(args.seed)]
        cmd += ['--ai', ais[0]] if solo else ['--wall', args.wall, '--players', ','.join(ais)]
        start = time.monotonic()
        proc = subprocess.run(cmd, stdout=subprocess.PIPE, check=True)
        d = json.loads(proc.stdout)
        if (d['mode'] != mode or d['seed'] != args.seed or d['games'] != count
                or [p['ai'] for p in d['players']] != ais
                or [p['seat'] for p in d['players']] != list(range(len(ais)))
                or not 0 <= d['draws'] <= d['rounds'] or d['rounds'] < count
                or (solo and d['rounds'] != count)
                or (not solo and (d['wall'] != args.wall or any(sum(p['ranks']) != count for p in d['players'])))):
            raise ValueError(f'{name}: 出力と実行条件が一致しません')
        save(name + '.json', d)
        runs.append(dict(name=name, args=cmd[1:], seconds=round(time.monotonic() - start, 3)))
        print(f"{name}: {runs[-1]['seconds']}秒", file=sys.stderr, flush=True)
        return d

    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
    config = dict(vars(args), revision=revision, threads=os.environ.get('RAYON_NUM_THREADS', 'auto'),
                  modified=bool(subprocess.check_output(['git','status','--porcelain','--',
                      'Cargo.toml','Cargo.lock','mahjong_ai/src','mahjong_core/src','simulator/src'])))
    save('config.json', config)
    solo = None
    if args.solo:
        a = run('solo-target', [args.target])
        b = run('solo-reference', [args.reference])
        solo = compare([(a, 0)], [(b, 0)])
    control = run('control', [args.reference] * 4)
    target, reference, seats = [], [], []
    for seat in range(4):
        players = [args.reference] * 4
        players[seat] = args.target
        target.append((run(f'seat-{seat}', players), seat))
        reference.append((control, seat))
        seats.append(compare(target[-1:], reference[-1:])['delta'])
    summary = dict(config=config, runs=runs, solo=solo,
                   four=compare(target, reference), seat_deltas=seats, four_unique_seeds=n)
    save('summary.json', summary)
    print(out / 'summary.json')


if __name__ == '__main__':
    main()
