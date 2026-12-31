//! Reads as much of a qcow2 file as it takes to know that it is one, stands alone and is all there.
//! The format: <https://www.qemu.org/docs/master/interop/qcow2.html>

use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::unix::fs::FileExt as _;

const NOT_ONE: &str = "it is not a qcow2 disk image";
const DAMAGED: &str = "it is damaged, or a part of it is missing";
const UNREADABLE: &str = "it cannot be read";
/// Where a table or a cluster starts, in an entry of a table.
const OFFSET: u64 = 0x00ff_ffff_ffff_fe00;

/// The size in bytes of the disk that is in this file, or why no VM may start from it.
///
/// A qcow2 can name another file, and QEMU then reads that one: `/etc/shadow` of the server, for example.
pub(super) fn disk_size(file: &File) -> Result<u64, &'static str> {
    let mut header = [0_u8; 104];
    file.read_exact_at(&mut header, 0)
        .map_err(|error| because(&error, NOT_ONE))?;
    let number = |at: usize, length: usize| {
        let bytes = header.get(at..at + length).unwrap_or_default().iter();
        bytes.fold(0_u64, |sum, byte| sum << 8 | u64::from(*byte))
    };
    let (magic, version, size) = (number(0, 4), number(4, 4), number(24, 8));
    if magic != 0x5146_49fb || !(2..=3).contains(&version) {
        return Err(NOT_ONE);
    }
    // Version 2 ends before the features. Bit 2 says that the data is in another file.
    let features = if version == 3 { number(72, 8) } else { 0 };
    if number(8, 8) != 0 || features & 0b100 != 0 {
        return Err("it needs another file, so it is not complete by itself");
    }
    if number(32, 4) != 0 {
        return Err("it is encrypted");
    }
    // Bit 1: QEMU found it damaged. Bits 0 and 3, not closed properly and how it is compressed, change nothing here.
    if features & 0b10 != 0 {
        return Err(DAMAGED);
    }
    if features & !0b1001 != 0 {
        return Err(
            "it uses a newer form of qcow2. `qemu-img convert -O qcow2` makes one that works",
        );
    }
    match size {
        0 => return Err("its disk is empty"),
        size if size > 16 << 40 => return Err("its disk is larger than 16 TiB"),
        _ => {}
    }
    let disk = Disk {
        file,
        length: file
            .metadata()
            .map_err(|error| because(&error, UNREADABLE))?
            .len(),
        cluster_bits: match number(20, 4) {
            bits @ 9..=21 => bits,
            _ => return Err(DAMAGED),
        },
        size,
    };
    disk.has_table(number(48, 8), number(56, 4) << disk.cluster_bits)?;
    disk.is_complete(number(40, 8), number(36, 4))?;
    Ok(size)
}

fn because(error: &io::Error, too_short: &'static str) -> &'static str {
    match error.kind() {
        ErrorKind::UnexpectedEof => too_short,
        _ => UNREADABLE,
    }
}

fn is_there(is_there: bool) -> Result<(), &'static str> {
    if is_there { Ok(()) } else { Err(DAMAGED) }
}

struct Disk<'a> {
    file: &'a File,
    length: u64,
    cluster_bits: u64,
    size: u64,
}

impl Disk<'_> {
    /// Follows every entry of both levels of tables. A file that was cut off names places after its end, and
    /// QEMU would give a VM zeros or an error for them, long after the image was added.
    fn is_complete(&self, table: u64, entries: u64) -> Result<(), &'static str> {
        let cluster = 1 << self.cluster_bits;
        let per_table = cluster / 8 * cluster;
        let needed = self.size.div_ceil(per_table);
        // QEMU opens no file with a first table above 32 MiB.
        if entries < needed || needed > 4 << 20 {
            return Err(DAMAGED);
        }
        self.has_table(table, needed * 8)?;
        for (second, before) in self.entries(table, needed)?.zip(0..) {
            let start = before * per_table;
            let second = second & OFFSET;
            if second == 0 {
                continue;
            }
            self.has_table(second, cluster)?;
            let last = (self.size - start).div_ceil(cluster).min(cluster / 8);
            for (entry, at) in self.entries(second, last)?.zip(0..) {
                self.has_data(entry, self.size - start - at * cluster)?;
            }
        }
        Ok(())
    }

    /// `left` is how much of the disk there is from the start of this cluster on.
    fn has_data(&self, entry: u64, left: u64) -> Result<(), &'static str> {
        const IS_COMPRESSED: u64 = 1 << 62;
        if entry & IS_COMPRESSED != 0 {
            // First where it starts, to the byte, and above that how many sectors follow the first one.
            let bits = 62 - (self.cluster_bits - 8);
            let start = entry & ((1 << bits) - 1);
            let more = (entry & (IS_COMPRESSED - 1)) >> bits;
            // The last sector may be there in part: nothing says how much of it is used.
            let sectors = self.length.div_ceil(512);
            return is_there(start / 512 + more < sectors);
        }
        match entry & OFFSET {
            0 => Ok(()),
            start if !self.is_aligned(start) => Err(DAMAGED),
            start => self.reaches(start + left.min(1 << self.cluster_bits)),
        }
    }

    fn has_table(&self, start: u64, length: u64) -> Result<(), &'static str> {
        if start == 0 || length == 0 || !self.is_aligned(start) {
            return Err(DAMAGED);
        }
        self.reaches(start.checked_add(length).ok_or(DAMAGED)?)
    }

    fn is_aligned(&self, start: u64) -> bool {
        start.trailing_zeros() >= u32::try_from(self.cluster_bits).unwrap_or(u32::MAX)
    }

    fn reaches(&self, end: u64) -> Result<(), &'static str> {
        is_there(end <= self.length)
    }

    fn entries(&self, table: u64, count: u64) -> Result<impl Iterator<Item = u64>, &'static str> {
        let length = usize::try_from(count * 8).ok().ok_or(DAMAGED)?;
        let mut bytes = vec![0_u8; length];
        self.file
            .read_exact_at(&mut bytes, table)
            .map_err(|error| because(&error, DAMAGED))?;
        let (entries, _) = bytes.as_chunks::<8>();
        let entries: Vec<u64> = entries.iter().map(|one| u64::from_be_bytes(*one)).collect();
        Ok(entries.into_iter())
    }
}
