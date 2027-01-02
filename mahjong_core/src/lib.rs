#[cfg(feature = "engine")]
pub mod agari;
#[cfg(feature = "engine")]
pub mod fast_agari;
#[cfg(feature = "engine")]
pub mod fbs_utils;
#[cfg(feature = "engine")]
pub mod game_process;
#[cfg(feature = "load-pailist")]
pub mod load_pailist;
#[allow(clippy::all, unused_imports)]
pub mod mahjong_generated;
#[cfg(feature = "engine")]
pub mod play_log;
mod rule_config;
pub mod shanten;
#[cfg(feature = "engine")]
pub mod yaku;

#[cfg(feature = "ecs")]
pub mod components;
#[cfg(feature = "engine")]
mod rules;
#[cfg(feature = "ecs")]
pub mod systems;
