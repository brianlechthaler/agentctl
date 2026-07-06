//! Core library for agentctl — LangChain-style agents powered by [rig](https://rig.rs).

pub mod agent;
pub mod chain;
pub mod error;
pub mod extractor;
pub mod memory;
pub mod models;
pub mod prompt;
pub mod provider;
pub mod rag;
pub mod secrets;
pub mod service;
pub mod store;
pub mod tools;

pub use error::{AgentCtlError, Result};
pub use service::{default_data_path, AgentCtlService};
