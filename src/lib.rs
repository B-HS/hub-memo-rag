//! Turns the memos of the hub into vectors, on a computer that has the time for it.
//!
//! It asks the hub for work, so nothing has to reach this computer from outside. What it reads stays in memory.

mod config;
mod embedder;
mod hub;
mod secret;
mod vector;
mod worker;

pub use config::{Config, ConfigError};
pub use embedder::Prompts;
pub use secret::Secret;
pub use worker::Worker;
