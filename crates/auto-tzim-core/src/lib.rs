#[cfg(not(unix))]
compile_error!("auto-tzim currently supports Unix platforms only");

/// Version of the core library.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod config;

pub mod batch;
pub mod discovery;
pub mod hash;
pub mod planner;
pub mod stability;
pub mod summary;

pub mod adapter;
pub mod json;
pub mod runner;
pub mod staging;

pub mod apply;
pub mod cooldown;
pub mod history;
pub mod install;

mod eligibility;
pub mod logs;
pub mod pause;
pub mod state;
