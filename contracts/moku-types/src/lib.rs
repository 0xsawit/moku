#![no_std]
//! Shared building blocks for the Moku contracts.
//!
//! Every contract depends on this crate so that the units, the SEP-40 `Asset`
//! type and the cross-contract interfaces are defined exactly once. Think of
//! it as the `interfaces/` + `libraries/` folder of a Solidity project.

pub mod constants;
pub mod interfaces;
pub mod math;
pub mod types;

pub use constants::*;
pub use interfaces::*;
pub use types::*;
