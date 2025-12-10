# Azure Disk Encryption Manager

A cross-platform Rust library for managing disk encryption on Windows and Linux systems.

## Features

- **List Volumes**: Enumerate all writable NTFS (Windows) or ext4 (Linux) volumes
- **Enable Encryption**: 
  - Windows: BitLocker encryption
  - Linux: LUKS encryption via cryptsetup
- **Check Encryption Status**: Determine if a volume is encrypted

## Platform Support

### Windows
- Uses BitLocker for disk encryption
- Requires administrator privileges
- Supports NTFS volumes

### Linux
- Uses cryptsetup/LUKS for disk encryption
- Requires root privileges
- Supports ext4 filesystems
- Requires cryptsetup to be installed

## Usage

### List Volumes

```rust
use az_disk_enc::list_volumes;

let volumes = list_volumes()?;
for vol in volumes {
    println!("Device: {}", vol.device);
    println!("Filesystem: {}", vol.filesystem);
    println!("Total Size: {} bytes", vol.total_size);
}
```

### Enable Encryption

```rust
use az_disk_enc::enable_encryption;

// Windows: Enable BitLocker on C: drive
enable_encryption("C:", None)?;

// Linux: Enable LUKS on /dev/sdb1
enable_encryption("/dev/sdb1", Some("my-password"))?;
```

### Check Encryption Status

```rust
use az_disk_enc::is_encrypted;

let encrypted = is_encrypted("C:")?;
println!("Volume encrypted: {}", encrypted);
```

## Building

```bash
cargo build --release
```

## Running

```bash
# Run the example program
cargo run

# Run with administrator/root privileges for encryption operations
# Windows (PowerShell as Administrator):
cargo run

# Linux:
sudo cargo run
```

## Requirements

### Windows
- Windows 10/11 Pro, Enterprise, or Education (BitLocker support)
- Administrator privileges

### Linux
- cryptsetup package installed
- Root privileges
- ext4 filesystem support

## Installation of Dependencies

### Linux (Ubuntu/Debian)
```bash
sudo apt-get install cryptsetup
```

### Linux (RHEL/Fedora)
```bash
sudo dnf install cryptsetup
```

## Security Notes

⚠️ **Important Security Considerations:**

1. **Password Handling**: The current implementation demonstrates basic functionality. In production:
   - Use secure password input methods
   - Never hardcode passwords
   - Consider using key management systems

2. **Encryption Operations**: 
   - Always backup data before encryption
   - Store recovery keys securely
   - Test encryption/decryption in non-production environments first

3. **Privileges**: Encryption operations require elevated privileges. Ensure proper security context.

## License

MIT
