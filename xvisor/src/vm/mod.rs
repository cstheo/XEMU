//! Per-VM types: the guest's RAM backing, its loader, and the `Zone`
//! aggregator that owns a vCPU + entry GPA + RAM extent.

pub mod loader;
pub mod zone;
