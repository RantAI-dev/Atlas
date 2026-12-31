//! Reads as much of a qcow2 file as it takes to know that it is one and stands alone.
//! The format: <https://www.qemu.org/docs/master/interop/qcow2.html>

use std::fs::File;
use std::io::Read as _;

/// The size in bytes of the disk that is in this file, or why no VM may start from it.
///
/// A qcow2 can name another file, and QEMU then reads that one: `/etc/shadow` of the server, for example.
pub(super) fn disk_size(file: &mut File) -> Result<u64, &'static str> {
    const NOT_ONE: &str = "it is not a qcow2 disk image";
    let mut header = [0_u8; 104];
    file.read_exact(&mut header)
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::UnexpectedEof => NOT_ONE,
            _ => "it cannot be read",
        })?;
    let number = |at: usize, length: usize| {
        let bytes = header.iter().skip(at).take(length);
        bytes.fold(0_u64, |sum, byte| sum << 8 | u64::from(*byte))
    };
    let (magic, version) = (number(0, 4), number(4, 4));
    if magic != 0x5146_49fb || !(2..=3).contains(&version) {
        return Err(NOT_ONE);
    }
    // Version 2 ends before the features. Bit 2 says that the data is in another file.
    let has_data_file = version == 3 && number(72, 8) & 0b100 != 0;
    if number(8, 8) != 0 || has_data_file {
        return Err("it needs another file, so it is not complete by itself");
    }
    if number(32, 4) != 0 {
        return Err("it is encrypted");
    }
    match number(24, 8) {
        0 => Err("its disk is empty"),
        size if size > 16 << 40 => Err("its disk is larger than 16 TiB"),
        size => Ok(size),
    }
}
