#![deny(unsafe_code)]

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod big;
pub mod cancellation;
pub mod cli;
pub mod compile;
mod compile_batch;
pub mod fix_assets;
pub mod hash;
pub mod linked_stream;
pub mod manifest;
pub mod sdk_references;
