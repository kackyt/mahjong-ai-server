//! 固定シードの対局を並列実行する。外部のAIは `Player` を実装し、生成関数を登録する。
//!
//! ```no_run
//! use simulator::{Simulator, Wall, strategy::Ai};
//! use simulator::player::{Player, View, Offer, Turn, Reaction};
//! use anyhow::Result;
//!
//! // 呼び出し側だけで定義する、和了以外はツモ切りするプレイヤー。
//! struct DrawOnly;
//! impl Player for DrawOnly {
//!     fn turn(&mut self, v: &View, win: bool, _: u64) -> Result<Turn> {
//!         if win { return Ok(Turn::Tsumo); }
//!         Ok(Turn::Discard { index: v.me().tehai_len as usize, riichi: false })
//!     }
//!     fn react(&mut self, _: &View, offer: &Offer) -> Result<Reaction> {
//!         Ok(if offer.ron { Reaction::Ron } else { Reaction::Pass })
//!     }
//! }
//!
//! let sim = Simulator::builder()
//!     .seed(0).games(100).wall(Wall::Duplicate)
//!     .player("試作", || Box::new(DrawOnly))
//!     .player("比較", || Ai::Baseline.create())
//!     .player("比較", || Ai::Baseline.create())
//!     .player("比較", || Ai::Baseline.create())
//!     .build()?;
//! sim.run()?.save_json("result.json")?;
//! # Ok::<(), anyhow::Error>(())
//! ```
pub mod player;
mod runner;
pub mod simulation;
pub mod statistics;
pub mod strategy;
pub use runner::{Report, Simulator, SimulatorBuilder, Wall};
