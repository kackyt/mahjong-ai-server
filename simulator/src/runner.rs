use crate::{player::Player, simulation::play_with_players, statistics::Stats};
use anyhow::{ensure, Context, Result};
use rayon::prelude::*;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::Path;

#[derive(Debug, Default, Clone, Copy, clap::ValueEnum, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Wall {
    /// 席ごとに通常ツモの列を固定する。
    #[default]
    Duplicate,
    /// 全席で通常の牌山を共有する。
    Shared,
}

// スレッド間で共有するのは生成関数のみ。Player の状態は試行の中で完結する。
type Factory = dyn Fn() -> Result<Box<dyn Player>> + Send + Sync;
struct Entry {
    name: String,
    create: Box<Factory>,
    diagnostics: bool,
    supports_solo: bool,
}

/// 1席なら一人打ち、4席なら四人打ち。登録順は起家からの席順。
pub struct SimulatorBuilder {
    seed: u64,
    games: u32,
    wall: Wall,
    entries: Vec<Entry>,
}

impl SimulatorBuilder {
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }
    pub fn games(mut self, games: u32) -> Self {
        self.games = games;
        self
    }
    pub fn wall(mut self, wall: Wall) -> Self {
        self.wall = wall;
        self
    }
    /// 各試行で新しいプレイヤーを生成する。同名の席も別々に集計する。
    pub fn player(
        self,
        name: impl Into<String>,
        create: impl Fn() -> Box<dyn Player> + Send + Sync + 'static,
    ) -> Self {
        self.try_player(name, move || Ok(create()))
    }
    /// 生成に失敗した場合は途中集計を返さず、その試行のシードと席を報告する。
    pub fn try_player(
        self,
        name: impl Into<String>,
        create: impl Fn() -> Result<Box<dyn Player>> + Send + Sync + 'static,
    ) -> Self {
        self.register(name.into(), Box::new(create), true, true)
    }
    pub(crate) fn register(
        mut self,
        name: String,
        create: Box<Factory>,
        diagnostics: bool,
        supports_solo: bool,
    ) -> Self {
        self.entries.push(Entry {
            name,
            create,
            diagnostics,
            supports_solo,
        });
        self
    }
    pub fn build(self) -> Result<Simulator> {
        ensure!(
            matches!(self.entries.len(), 1 | 4),
            "1席または4席を指定してください"
        );
        ensure!(self.games > 0, "試行数は1以上を指定してください");
        ensure!(
            self.seed.checked_add(u64::from(self.games - 1)).is_some(),
            "シードの範囲が上限を超えています"
        );
        ensure!(
            self.entries.len() == 4 || self.wall == Wall::Duplicate,
            "一人打ちでは共有山を指定できません"
        );
        for (i, entry) in self.entries.iter().enumerate() {
            ensure!(
                self.entries.len() == 4 || entry.supports_solo,
                "{} は四人打ち専用です",
                entry.name
            );
            ensure!(!entry.name.trim().is_empty(), "席={i} AI名が空です");
        }
        Ok(Simulator(self))
    }
}

/// 同じ設定で再実行できる対局評価基盤。対局ごとの状態は保持しない。
pub struct Simulator(SimulatorBuilder);
impl Simulator {
    /// 既定はシード0、1試行、個人山。
    pub fn builder() -> SimulatorBuilder {
        SimulatorBuilder {
            seed: 0,
            games: 1,
            wall: Wall::Duplicate,
            entries: Vec::new(),
        }
    }
    pub fn run(&self) -> Result<Report> {
        self.run_order(&self.0.entries.iter().collect::<Vec<_>>())
    }
    /// 登録順を1席ずつ右にずらし、同じシード範囲で4配置を比較する。
    /// 返り値の添字は最初に登録したプレイヤーの席。合計試行数は games × 4。
    pub fn run_rotated(&self) -> Result<Vec<Report>> {
        ensure!(self.0.entries.len() == 4, "席替えには4席必要です");
        let mut order: Vec<_> = self.0.entries.iter().collect();
        let mut reports = Vec::with_capacity(4);
        for _ in 0..4 {
            reports.push(self.run_order(&order)?);
            order.rotate_right(1);
        }
        Ok(reports)
    }
    fn run_order(&self, order: &[&Entry]) -> Result<Report> {
        let SimulatorBuilder {
            seed, games, wall, ..
        } = self.0;
        let names: Vec<_> = order.iter().map(|e| e.name.as_str()).collect();
        let stats = (0..games)
            .into_par_iter()
            .map(|offset| {
                let seed = seed + u64::from(offset);
                let players = order
                    .iter()
                    .enumerate()
                    .map(|(i, e)| {
                        (e.create)()
                            .with_context(|| format!("seed={seed} 席={i} AI={} 生成失敗", e.name))
                    })
                    .collect::<Result<Vec<_>>>()?;
                play_with_players(seed, players, wall == Wall::Shared)
                    .with_context(|| format!("AI={names:?}"))
            })
            .try_reduce(Stats::default, |a, b| Ok(a.merge(b)))?;
        let players = stats.players_with(&names, i64::from(games), |i| order[i].diagnostics);
        Ok(Report(json!({
            "mode": if order.len() == 1 { "1p" } else { "4p" },
            "seed": seed, "games": games, "wall": wall,
            "rounds": stats.rounds, "draws": stats.draws, "players": players
        })))
    }
}

/// CLIと同じ形式の集計結果。
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Report(Value);
impl Report {
    pub fn as_json(&self) -> &Value {
        &self.0
    }
    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)? + "\n")
    }
    pub fn save_json(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        std::fs::write(path, self.to_json()?)
            .with_context(|| format!("集計結果の保存に失敗しました: {}", path.display()))
    }
}
