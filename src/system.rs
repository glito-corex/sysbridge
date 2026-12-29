//! Information about the machine.

use crate::{platform, Result};

/// A snapshot of system information.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SystemInfo {
    /// Operating system family.
    pub os_name: &'static str,
    /// Version as `major.minor.build`.
    pub os_version: String,
    /// CPU architecture the program was built for.
    pub arch: &'static str,
    /// Logical processors available to this process.
    pub cpu_count: usize,
    /// Physical memory in bytes.
    pub total_memory: u64,
    /// Available physical memory in bytes.
    pub available_memory: u64,
    /// Computer name.
    pub host_name: String,
    /// Name of the current user.
    pub user_name: String,
}

/// Collects system information.
pub fn info() -> Result<SystemInfo> {
    platform::system::info()
}
