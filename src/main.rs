use az_disk_enc::{list_volumes, enable_encryption, is_encrypted};
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    println!("Disk Encryption Manager\n");
    
    // List all writable NTFS/ext4 volumes
    println!("Listing writable NTFS/ext4 volumes:");
    println!("{:-<80}", "");
    
    let volumes = list_volumes()?;
    
    if volumes.is_empty() {
        println!("No writable NTFS or ext4 volumes found.");
    } else {
        for vol in &volumes {
            println!("Device: {}", vol.device);
            if let Some(mount) = &vol.mount_point {
                println!("  Mount Point: {}", mount);
            }
            println!("  Filesystem: {}", vol.filesystem);
            println!("  Total Size: {} GB", vol.total_size / 1_000_000_000);
            println!("  Available: {} GB", vol.available_size / 1_000_000_000);
            println!("  Writable: {}", vol.is_writable);
            
            // Check encryption status
            match is_encrypted(&vol.device) {
                Ok(encrypted) => println!("  Encrypted: {}", encrypted),
                Err(_) => println!("  Encrypted: Unable to determine"),
            }
            println!();
        }
    }
    
    Ok(())
}
