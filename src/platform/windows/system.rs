use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::System::SystemInformation::{
    ComputerNameDnsHostname, GetComputerNameExW, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    OSVERSIONINFOW,
};
use windows_sys::Win32::System::WindowsProgramming::GetUserNameW;

use super::last_error;
use crate::system::SystemInfo;
use crate::Result;

pub(crate) fn info() -> Result<SystemInfo> {
    let mut host = [0u16; 256];
    let mut host_length = host.len() as u32;
    let mut user = [0u16; 257];
    let mut user_length = user.len() as u32;
    // SAFETY: plain C structs for which zero is valid; sizes are set before use.
    let (version, memory) = unsafe {
        let mut version: OSVERSIONINFOW = std::mem::zeroed();
        version.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
        RtlGetVersion(&mut version);
        let mut memory: MEMORYSTATUSEX = std::mem::zeroed();
        memory.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut memory) == 0 {
            return Err(last_error("GlobalMemoryStatusEx"));
        }
        if GetComputerNameExW(ComputerNameDnsHostname, host.as_mut_ptr(), &mut host_length) == 0 {
            return Err(last_error("GetComputerNameExW"));
        }
        if GetUserNameW(user.as_mut_ptr(), &mut user_length) == 0 {
            return Err(last_error("GetUserNameW"));
        }
        (version, memory)
    };
    Ok(SystemInfo {
        os_name: "Windows",
        os_version: format!(
            "{}.{}.{}",
            version.dwMajorVersion, version.dwMinorVersion, version.dwBuildNumber
        ),
        arch: std::env::consts::ARCH,
        cpu_count: std::thread::available_parallelism().map_or(1, |n| n.get()),
        total_memory: memory.ullTotalPhys,
        available_memory: memory.ullAvailPhys,
        host_name: String::from_utf16_lossy(&host[..host_length as usize]),
        // The returned length counts the terminating NUL.
        user_name: String::from_utf16_lossy(&user[..(user_length as usize).saturating_sub(1)]),
    })
}
