//! Shared modules for the WinRun Lab binaries.
//!
//! Everything here uses the Rust standard library only. No crate is
//! downloaded at build time, so an offline host can build the tree.

pub mod audio;
pub mod capture;
pub mod cfg;
pub mod display;
pub mod doctor;
pub mod json;
pub mod launch;
pub mod pe;
pub mod proc;
pub mod proxy;
pub mod setup;
pub mod sha256;
