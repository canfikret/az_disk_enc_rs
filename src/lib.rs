use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fmt;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Volume {
    pub device: String,
    pub mount_point: Option<String>,
    pub filesystem: String,
    pub total_size: u64,
    pub available_size: u64,
    pub is_writable: bool,
}

#[derive(Debug)]
pub struct DiskEncryptionError {
    message: String,
}

impl fmt::Display for DiskEncryptionError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Disk Encryption Error: {}", self.message)
    }
}

impl Error for DiskEncryptionError {}

impl DiskEncryptionError {
    pub fn new(message: String) -> Self {
        DiskEncryptionError { message }
    }
}

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// List all volumes that are writable and use NTFS or ext4 filesystem
pub fn list_volumes() -> Result<Vec<Volume>> {
    #[cfg(windows)]
    return windows_impl::list_volumes();
    
    #[cfg(unix)]
    return unix_impl::list_volumes();
}

/// Enable disk encryption on the specified volume
/// On Windows: Uses BitLocker
/// On Linux: Uses cryptsetup (LUKS)
pub fn enable_encryption(device: &str, password: Option<&str>) -> Result<()> {
    #[cfg(windows)]
    return windows_impl::enable_bitlocker(device, password);
    
    #[cfg(unix)]
    return unix_impl::enable_cryptsetup(device, password);
}

/// Check if a volume is encrypted
pub fn is_encrypted(device: &str) -> Result<bool> {
    #[cfg(windows)]
    return windows_impl::is_bitlocker_enabled(device);
    
    #[cfg(unix)]
    return unix_impl::is_luks_encrypted(device);
}

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::process::Command;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetVolumeInformationW, GetLogicalDrives,
    };

    pub fn list_volumes() -> Result<Vec<Volume>> {
        let mut volumes = Vec::new();
        
        unsafe {
            let drives = GetLogicalDrives();
            
            for i in 0..26 {
                if (drives & (1 << i)) != 0 {
                    let drive_letter = (b'A' + i) as char;
                    let drive_path = format!("{}:\\", drive_letter);
                    
                    if let Some(volume) = get_volume_info(&drive_path) {
                        if volume.filesystem == "NTFS" && volume.is_writable {
                            volumes.push(volume);
                        }
                    }
                }
            }
        }
        
        Ok(volumes)
    }

    fn get_volume_info(path: &str) -> Option<Volume> {
        let path_wide: Vec<u16> = OsStr::new(path)
            .encode_wide()
            .chain(Some(0))
            .collect();

        unsafe {
            let mut free_bytes: u64 = 0;
            let mut total_bytes: u64 = 0;
            let mut total_free_bytes: u64 = 0;

            let result = GetDiskFreeSpaceExW(
                windows::core::PCWSTR(path_wide.as_ptr()),
                Some(&mut free_bytes as *mut u64),
                Some(&mut total_bytes as *mut u64),
                Some(&mut total_free_bytes as *mut u64),
            );

            if result.is_err() {
                return None;
            }

            let mut fs_name_buf = vec![0u16; 256];
            let mut vol_name_buf = vec![0u16; 256];
            let mut serial_number: u32 = 0;
            let mut max_component_len: u32 = 0;
            let mut file_system_flags: u32 = 0;

            let vol_result = GetVolumeInformationW(
                windows::core::PCWSTR(path_wide.as_ptr()),
                Some(&mut vol_name_buf),
                Some(&mut serial_number),
                Some(&mut max_component_len),
                Some(&mut file_system_flags),
                Some(&mut fs_name_buf),
            );

            if vol_result.is_err() {
                return None;
            }

            let fs_name = String::from_utf16_lossy(&fs_name_buf)
                .trim_end_matches('\0')
                .to_string();

            // Check if writable (not read-only)
            let is_writable = (file_system_flags & 0x00080000) == 0; // FILE_READ_ONLY_VOLUME

            Some(Volume {
                device: path.trim_end_matches('\\').to_string(),
                mount_point: Some(path.to_string()),
                filesystem: fs_name,
                total_size: total_bytes,
                available_size: free_bytes,
                is_writable,
            })
        }
    }

    pub fn enable_bitlocker(drive: &str, _password: Option<&str>) -> Result<()> {
        // Use PowerShell to enable BitLocker
        let drive_letter = drive.trim_end_matches(":\\");
        
        let output = Command::new("powershell")
            .args(&[
                "-Command",
                &format!("Enable-BitLocker -MountPoint {}:\\ -EncryptionMethod XtsAes256 -UsedSpaceOnly -RecoveryPasswordProtector", drive_letter)
            ])
            .output()?;

        if !output.status.success() {
            let error_msg = String::from_utf8_lossy(&output.stderr);
            return Err(Box::new(DiskEncryptionError::new(format!(
                "Failed to enable BitLocker: {}",
                error_msg
            ))));
        }

        Ok(())
    }

    pub fn is_bitlocker_enabled(drive: &str) -> Result<bool> {
        let drive_letter = drive.trim_end_matches(":\\");
        
        let output = Command::new("powershell")
            .args(&[
                "-Command",
                &format!("Get-BitLockerVolume -MountPoint {}:\\ | Select-Object -ExpandProperty ProtectionStatus", drive_letter)
            ])
            .output()?;

        if output.status.success() {
            let status = String::from_utf8_lossy(&output.stdout);
            Ok(status.trim() == "On")
        } else {
            Ok(false)
        }
    }
}

#[cfg(unix)]
mod unix_impl {
    use super::*;
    use std::fs;
    use std::process::Command;

    pub fn list_volumes() -> Result<Vec<Volume>> {
        let mut volumes = Vec::new();
        
        // Read /proc/mounts to get mounted filesystems
        let mounts = fs::read_to_string("/proc/mounts")?;
        
        for line in mounts.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 3 {
                continue;
            }
            
            let device = parts[0];
            let mount_point = parts[1];
            let filesystem = parts[2];
            
            // Only include ext4 filesystems
            if filesystem == "ext4" {
                if let Some(volume) = get_volume_info(device, mount_point, filesystem) {
                    if volume.is_writable {
                        volumes.push(volume);
                    }
                }
            }
        }
        
        Ok(volumes)
    }

    fn get_volume_info(device: &str, mount_point: &str, filesystem: &str) -> Option<Volume> {
        use std::mem::MaybeUninit;
        
        let mount_cstr = std::ffi::CString::new(mount_point).ok()?;
        
        unsafe {
            let mut statfs_buf: MaybeUninit<libc::statvfs> = MaybeUninit::uninit();
            
            if libc::statvfs(mount_cstr.as_ptr(), statfs_buf.as_mut_ptr()) != 0 {
                return None;
            }
            
            let statfs = statfs_buf.assume_init();
            
            let total_size = statfs.f_blocks * statfs.f_frsize;
            let available_size = statfs.f_bavail * statfs.f_frsize;
            
            // Check if writable (not mounted read-only)
            let is_writable = (statfs.f_flag & libc::ST_RDONLY as u64) == 0;
            
            Some(Volume {
                device: device.to_string(),
                mount_point: Some(mount_point.to_string()),
                filesystem: filesystem.to_string(),
                total_size,
                available_size,
                is_writable,
            })
        }
    }

    pub fn enable_cryptsetup(device: &str, password: Option<&str>) -> Result<()> {
        // Check if cryptsetup is available
        let check = Command::new("which")
            .arg("cryptsetup")
            .output()?;
            
        if !check.status.success() {
            return Err(Box::new(DiskEncryptionError::new(
                "cryptsetup is not installed".to_string()
            )));
        }

        // Initialize LUKS on the device
        let mut cmd = Command::new("cryptsetup");
        cmd.args(&["luksFormat", "--type", "luks2", device]);
        
        if let Some(pwd) = password {
            // In production, use a more secure method to pass the password
            cmd.stdin(std::process::Stdio::piped());
        }
        
        let output = cmd.output()?;
        
        if !output.status.success() {
            let error_msg = String::from_utf8_lossy(&output.stderr);
            return Err(Box::new(DiskEncryptionError::new(format!(
                "Failed to enable LUKS encryption: {}",
                error_msg
            ))));
        }

        Ok(())
    }

    pub fn is_luks_encrypted(device: &str) -> Result<bool> {
        let output = Command::new("cryptsetup")
            .args(&["isLuks", device])
            .output()?;

        Ok(output.status.success())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_volumes() {
        let volumes = list_volumes().unwrap();
        println!("Found {} volumes", volumes.len());
        for vol in volumes {
            println!("{:?}", vol);
        }
    }
}
