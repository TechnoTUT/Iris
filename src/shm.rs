//! Frames handed to the Duo's small core, which drives the UART. The block is
//! in the memory reserved for that core. `seq` is odd while the data changes.
//! The same layout is in dmx-core/duo/dmx/src/lib.rs.

use std::fs::OpenOptions;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::path::Path;
use std::ptr::{self, NonNull};

const PHYSICAL: libc::off_t = 0x83ff_e000;
const SIZE: usize = 4096;
/// The page after the block is the small core's status page (dmx-core,
/// `cv1800b_duo.h`), which this side only reads.
const STATUS_AT: libc::off_t = SIZE as libc::off_t;
const AT_FRAMES: usize = 0;
const AT_STATE: usize = 3;
const MAGIC: u32 = 0x3158_4d44; // "DMX1"

// Offsets in words.
const AT_MAGIC: usize = 0;
const AT_SEQ: usize = 1;
const AT_CHANNELS: usize = 2;
/// ArtDmx packets taken so far. The small core blinks its LED while this changes.
const AT_RECEIVED: usize = 3;
const AT_DATA: usize = 4;

/// The mapping lasts as long as the process.
pub struct Block(NonNull<u32>, NonNull<u32>);

/// What the small core says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Core {
    /// Frames sent so far; changes while the core works.
    pub frames: u32,
    pub state: u32,
}

/// Orders the accesses as seen by the other core. The mapping of /dev/mem can
/// be I/O memory, which `std::sync::atomic::fence` does not cover on RISC-V.
fn barrier() {
    #[cfg(target_arch = "riscv64")]
    // SAFETY: a fence instruction changes no registers or memory.
    unsafe {
        std::arch::asm!("fence iorw, iorw");
    }
    #[cfg(not(target_arch = "riscv64"))]
    std::sync::atomic::fence(std::sync::atomic::Ordering::SeqCst);
}

impl Block {
    /// The block at its physical address in /dev/mem, or at the start of a
    /// regular file (tests).
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_SYNC)
            .open(path)?;
        let offset = if file.metadata()?.file_type().is_char_device() {
            PHYSICAL
        } else {
            file.set_len(2 * SIZE as u64)?;
            0
        };
        let map = |offset, prot| {
            // SAFETY: a new shared mapping at an address the kernel chooses.
            let map = unsafe {
                libc::mmap(
                    ptr::null_mut(),
                    SIZE,
                    prot,
                    libc::MAP_SHARED,
                    file.as_raw_fd(),
                    offset,
                )
            };
            if map == libc::MAP_FAILED {
                return Err(io::Error::last_os_error());
            }
            NonNull::new(map.cast()).ok_or_else(|| io::Error::other("mmap returned a null pointer"))
        };
        Ok(Self(
            map(offset, libc::PROT_READ | libc::PROT_WRITE)?,
            map(offset + STATUS_AT, libc::PROT_READ)?,
        ))
    }

    /// The small core's frame counter and state.
    pub fn core(&self) -> Core {
        // SAFETY: both offsets are inside the mapping of the status page.
        let read = |at| unsafe { self.1.as_ptr().add(at).read_volatile() };
        Core {
            frames: read(AT_FRAMES),
            state: read(AT_STATE),
        }
    }

    fn read(&self, at: usize) -> u32 {
        // SAFETY: `at` is one of the offsets above, inside the mapping.
        unsafe { self.0.as_ptr().add(at).read_volatile() }
    }

    fn write(&mut self, at: usize, value: u32) {
        // SAFETY: as in `read`.
        unsafe { self.0.as_ptr().add(at).write_volatile(value) }
    }

    /// Word accesses only: the mapping is uncached.
    pub fn publish(&mut self, channels: usize, received: u32, dmx: &[u8; 512]) {
        let seq = self.read(AT_SEQ) | 1;
        self.write(AT_SEQ, seq);
        barrier();
        self.write(AT_CHANNELS, channels as u32);
        self.write(AT_RECEIVED, received);
        for (i, word) in dmx.as_chunks::<4>().0.iter().enumerate() {
            self.write(AT_DATA + i, u32::from_ne_bytes(*word));
        }
        barrier();
        self.write(AT_SEQ, seq.wrapping_add(1));
        self.write(AT_MAGIC, MAGIC);
    }
}
