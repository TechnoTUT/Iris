//! DMX512 out of UART2, sent by the C906L. Linux (`iris -S /dev/mem`) hands the
//! channel values over in shared memory; until it does, all channels are zero.
//!
//! Linux must not use UART2 and must leave its clocks on (the milkv-duo-debian
//! build with `DMX_CORE=small`). Linux also sets the UART source clock, so
//! nothing is sent before the clock reads 132 MHz.
#![no_std]

use core::ptr::{read_volatile, write_volatile};

mod regs {
    pub const UART2: usize = 0x0416_0000;
    pub const DLL_THR: usize = UART2;
    pub const DLH_IER: usize = UART2 + 0x04;
    pub const FCR: usize = UART2 + 0x08;
    pub const LCR: usize = UART2 + 0x0c;
    pub const LSR: usize = UART2 + 0x14;
    pub const USR: usize = UART2 + 0x7c;

    /// Pad function of SD1_D2, header pin 6: 2 is UART2_TX.
    pub const PINMUX_SD1_D2: usize = 0x0300_1090;
    /// Pad function of IIC0_SCL, header pin 1 (GP0): 3 is XGPIOA[28].
    pub const PINMUX_IIC0_SCL: usize = 0x0300_104c;
    /// GPIOA data and direction.
    pub const GPIOA_DR: usize = 0x0302_0000;
    pub const GPIOA_DDR: usize = 0x0302_0004;

    pub const CLK_EN_1: usize = 0x0300_2004;
    pub const CLK_BYP_0: usize = 0x0300_2030;
    pub const DIV_CLK_CAM0_200: usize = 0x0300_20a8;

    /// Shared with Linux, see `src/shm.rs` of iris.
    pub const SHM_MAGIC: usize = 0x83ff_e000;
    pub const SHM_SEQ: usize = 0x83ff_e004;
    pub const SHM_CHANNELS: usize = 0x83ff_e008;
    /// ArtDmx packets `iris` has taken.
    pub const SHM_RECEIVED: usize = 0x83ff_e00c;
    pub const SHM_DATA: usize = 0x83ff_e010;

    /// Status page, see `cv1800b_duo.h`.
    pub const STATUS_COUNTER: usize = 0x83ff_f000;
    pub const STATUS_STATE: usize = 0x83ff_f00c;
}

const LCR_8N2: u32 = 0x07;
const LCR_BREAK: u32 = 0x40;
const LCR_DLAB: u32 = 0x80;
const LSR_THRE: u32 = 1 << 5;
const LSR_TEMT: u32 = 1 << 6;
const USR_BUSY: u32 = 1;
/// 132 MHz / (16 * 33) = 250000 baud.
const DIVISOR: u32 = 33;
/// UART clocks of UART2: functional (bit 18) and bus (bit 19).
const UART2_CLOCKS: u32 = 3 << 18;
/// disppll / 9, mux input 1: what milkv-duo-debian sets.
const CLOCK_132MHZ: u32 = 0x0009_0109;
const SHM_VALID: u32 = 0x3158_4d44; // "DMX1"

/// The status LED, on GP0.
const LED: u32 = 1 << 28;
/// Blink for this long after the last ArtDmx. A controller may repeat an
/// unchanged frame only every 4 s.
const ACTIVE_FRAMES: u32 = 4_500_000 / PERIOD_US as u32;
/// On and off times of the blink, in frames: one frame each, so the LED
/// changes with every frame sent (20 Hz at 40 frames a second).
const BLINK_FRAMES: u32 = 1;

const TICKS_PER_US: u64 = 25; // rdtime
const BREAK_US: u64 = 120;
const MAB_US: u64 = 16;
const PERIOD_US: u64 = 25_000; // 40 frames a second

const STATE_NO_CLOCK: u32 = 1;
const STATE_SENDING: u32 = 2;
const STATE_UART_STUCK: u32 = 3;

extern "C" {
    fn dly_tsk(dlytim_us: u32) -> i32;
    fn get_tim(systim_us: *mut u64) -> i32;
}

fn read(addr: usize) -> u32 {
    // SAFETY: only the addresses in `regs` (and offsets in the shared block)
    // are passed: registers and reserved memory of the CV1800B.
    unsafe { read_volatile(addr as *const u32) }
}

fn write(addr: usize, value: u32) {
    // SAFETY: as in `read`.
    unsafe { write_volatile(addr as *mut u32, value) }
}

fn ticks() -> u64 {
    let t: u64;
    // SAFETY: reads the time counter.
    unsafe { core::arch::asm!("rdtime {0}", out(reg) t) };
    t
}

fn spin_us(us: u64) {
    let end = ticks() + us * TICKS_PER_US;
    while ticks() < end {}
}

/// Waits until `done`, for at most `us`.
fn wait_for(us: u64, done: impl Fn() -> bool) -> bool {
    let end = ticks() + us * TICKS_PER_US;
    while !done() {
        if ticks() >= end {
            return false;
        }
    }
    true
}

fn clock_ready() -> bool {
    read(regs::DIV_CLK_CAM0_200) == CLOCK_132MHZ
        && read(regs::CLK_BYP_0) & (1 << 16) == 0
        && read(regs::CLK_EN_1) & UART2_CLOCKS == UART2_CLOCKS
}

/// The DesignWare UART ignores writes to LCR while busy, so read it back.
fn set_lcr(value: u32) -> bool {
    wait_for(1_000, || {
        write(regs::LCR, value);
        read(regs::LCR) & 0xff == value
    })
}

fn uart_init() -> bool {
    wait_for(100_000, || read(regs::USR) & USR_BUSY == 0);
    if !set_lcr(LCR_DLAB | LCR_8N2) {
        return false;
    }
    write(regs::DLL_THR, DIVISOR);
    write(regs::DLH_IER, 0);
    if !set_lcr(LCR_8N2) {
        return false;
    }
    write(regs::DLH_IER, 0); // no interrupts
    write(regs::FCR, 0x07); // FIFOs on and empty
    true
}

/// Takes the latest frame from Linux; keeps `frame` if there is none or it is
/// being written.
fn take_shared(frame: &mut [u8; 513], channels: &mut usize) {
    if read(regs::SHM_MAGIC) != SHM_VALID {
        return;
    }
    let seq = read(regs::SHM_SEQ);
    if seq & 1 != 0 {
        return;
    }
    let mut data = [0u32; 128];
    for (i, word) in data.iter_mut().enumerate() {
        *word = read(regs::SHM_DATA + 4 * i);
    }
    let n = read(regs::SHM_CHANNELS) as usize;
    if read(regs::SHM_SEQ) != seq || !(24..=512).contains(&n) {
        return;
    }
    for (i, word) in data.iter().enumerate() {
        frame[1 + 4 * i..5 + 4 * i].copy_from_slice(&word.to_le_bytes());
    }
    *channels = n;
}

/// The pad and the direction are set every time, as U-Boot sets the pad to
/// I2C0 after this core has started. Linux must leave GPIOA alone: the other
/// bits are kept by reading and writing back.
fn set_led(on: bool) {
    write(regs::PINMUX_IIC0_SCL, 3);
    write(regs::GPIOA_DDR, read(regs::GPIOA_DDR) | LED);
    let other = read(regs::GPIOA_DR) & !LED;
    write(regs::GPIOA_DR, if on { other | LED } else { other });
}

/// Whether Art-Net is arriving, from the packet count of `iris`.
struct Activity {
    received: u32,
    /// Frames since the count last changed.
    quiet: u32,
}

impl Activity {
    /// Called once a frame. 0 is a count with nothing received.
    fn update(&mut self, received: u32) -> bool {
        if received != self.received && received != 0 {
            self.quiet = 0;
        } else {
            self.quiet = self.quiet.saturating_add(1);
        }
        self.received = received;
        self.quiet < ACTIVE_FRAMES
    }
}

fn send(frame: &[u8]) -> bool {
    // The line must be idle before the break.
    if !wait_for(50_000, || read(regs::LSR) & LSR_TEMT != 0) || !set_lcr(LCR_8N2 | LCR_BREAK) {
        return false;
    }
    spin_us(BREAK_US);
    if !set_lcr(LCR_8N2) {
        return false;
    }
    spin_us(MAB_US);
    for &byte in frame {
        if !wait_for(1_000, || read(regs::LSR) & LSR_THRE != 0) {
            return false;
        }
        write(regs::DLL_THR, u32::from(byte));
    }
    true
}

#[no_mangle]
pub extern "C" fn dmx_task(_exinf: isize) {
    // Start code 0, then the channels: all dark.
    let mut frame = [0u8; 513];
    let mut channels = 512;
    let mut sent: u32 = 0;
    let mut ready = false;

    let mut activity = Activity {
        received: 0,
        quiet: ACTIVE_FRAMES,
    };

    // A block left over from before a warm reboot is not a frame.
    write(regs::SHM_MAGIC, 0);
    write(regs::SHM_RECEIVED, 0);
    if cfg!(feature = "pattern") {
        frame[1..10].copy_from_slice(&[1, 2, 4, 8, 16, 32, 64, 128, 0]);
    }

    loop {
        let mut start: u64 = 0;
        // SAFETY: a valid place for the kernel to write to.
        unsafe { get_tim(&mut start) };

        if !clock_ready() {
            ready = false;
            write(regs::STATUS_STATE, STATE_NO_CLOCK);
            set_led(false);
        } else {
            if !ready {
                ready = uart_init();
            }
            // U-Boot and Linux set pads at boot: set it for every frame.
            write(regs::PINMUX_SD1_D2, 2);
            if !cfg!(feature = "pattern") {
                take_shared(&mut frame, &mut channels);
            }
            if ready && send(frame.get(..=channels).unwrap_or(&frame)) {
                sent = sent.wrapping_add(1);
                write(regs::STATUS_COUNTER, sent);
                write(regs::STATUS_STATE, STATE_SENDING);
                // Lit while DMX is sent, blinking while Art-Net arrives.
                let blinking = activity.update(read(regs::SHM_RECEIVED));
                set_led(!blinking || (sent / BLINK_FRAMES).is_multiple_of(2));
            } else {
                ready = false;
                write(regs::STATUS_STATE, STATE_UART_STUCK);
                set_led(false);
            }
        }

        let mut now: u64 = 0;
        // SAFETY: as above.
        unsafe { get_tim(&mut now) };
        let left = PERIOD_US.saturating_sub(now - start).max(1_000);
        // SAFETY: called from task context.
        unsafe { dly_tsk(left as u32) };
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
