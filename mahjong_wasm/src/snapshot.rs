use super::*;

fn tile(t: &PaiT) -> Snapshot {
    json!({"paiNum":t.pai_num,"id":t.id,"isRiichi":t.is_riichi,"isNakare":t.is_nakare,"isTsumogiri":t.is_tsumogiri})
}
fn tiles(ts: &[PaiT]) -> Vec<Snapshot> {
    ts.iter().map(tile).collect()
}

impl Game {
    pub(super) fn snapshot(&self) -> Snapshot {
        let s = &self.state;
        let player_len = s.player_len as usize;
        let p = &s.players[0];
        let phase = match (&self.result, &self.reaction) {
            (Some(o), _) if o.finished => "matchEnd",
            (Some(_), _) => "handEnd",
            (_, Some(_)) => "reaction",
            _ if s.teban == 0 => "player",
            _ => "ai",
        };
        let mut ranks: Vec<usize> = (0..player_len).collect();
        ranks.sort_by_key(|&i| std::cmp::Reverse(s.players[i].score));
        let round = self
            .result
            .as_ref()
            .map_or([s.bakaze, s.oya, s.tsumobou], |o| o.round);
        let shanten = p.shanten();
        let can_riichi = phase == "player"
            && !p.is_riichi
            && p.is_tsumo
            && shanten <= 0
            && self.remaining() >= s.player_len
            && (0..=p.tehai_len as usize).any(|i| s.validate_riichi(i).is_ok());
        let rivers = s.players[..player_len]
            .iter()
            .map(|q| tiles(&q.kawahai[..q.kawahai_len as usize]))
            .collect::<Vec<_>>();
        let melds = s.players[..player_len]
            .iter()
            .map(|q| {
                q.mentsu[..q.mentsu_len as usize]
                    .iter()
                    .flat_map(|m| &m.pai_list[..m.pai_len as usize])
                    .map(|t| {
                        tile(&PaiT {
                            pai_num: t.pai_num,
                            id: t.id,
                            ..Default::default()
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        // 各プレイヤーの手牌の枚数（ツモ牌がある場合は+1）を計算する
        let hand_counts = s.players[..player_len]
            .iter()
            .map(|q| q.tehai_len as usize + usize::from(q.is_tsumo))
            .collect::<Vec<_>>();
        json!({
        "phase":phase,"round":round,"turn":s.teban,"remaining":self.remaining(),"sticks":s.riichibou,
        "scores":s.players[..player_len].iter().map(|q|q.score).collect::<Vec<_>>(),"ranks":ranks,
        "handCounts":hand_counts,
        "tehai":tiles(&p.tehai[..p.tehai_len as usize]),"tsumohai":p.is_tsumo.then(||tile(&p.tsumohai)),
        "riichi":p.is_riichi,"shanten":shanten,"rivers":rivers,"melds":melds,
        "dora":tiles(s.get_dora()),"ura":if self.result.as_ref().is_some_and(|o|o.reveal_ura){tiles(s.get_uradora())}else{vec![]},
        "canRiichi": can_riichi,
        "canTsumo":phase=="player" && s.evaluate_tsumo_agari_score()>0,
        "reaction":self.reaction.as_ref().map(|r|json!({"from":r.from,"tile":tile(&r.tile),"ron":r.ron,"pon":r.pon})),
        "result":self.result.as_ref().map(|o|&o.message),
        "rules":{"kuitan":s.rule.enable_kuitan,"atozuke":s.rule.enable_atozuke,"pinfuTsumo":!s.rule.disable_pinfu_tsumo,"players":s.player_len}
        })
    }
}
