//! i8080-core — the 8080 CPU and the Space Invaders machine.
//!
//! Zero I/O, zero external crates (see ARCHITECTURE.md). M1a skeleton: the
//! published interfaces and the RAM-backed memory map exist; opcode semantics
//! (M2), the shift register, IRQ scheduling and the video timing (M8+) land
//! in later milestones.

/// A memory-mapped device the CPU can read from and write to.
pub trait Bus {
    /// Read a byte from `addr`.
    fn read(&mut self, addr: u16) -> u8;
    /// Write `value` to `addr`.
    fn write(&mut self, addr: u16, value: u8);
}

/// RAM window of the Invaders machine: 0x0000–0x3FFF (16 KiB).
pub const RAM_BASE: u16 = 0x0000;
pub const RAM_END: u16 = 0x3FFF;

/// Video-RAM window (skeleton placeholder). The exact base/size and the
/// shift-register/IRQ wiring are confirmed against the Invaders hardware
/// reference (`.git/openloop-ref/invaders-hardware.html`) when the machine
/// is built out (M8+); the map below keeps them out of RAM for now.
pub const VIDEO_BASE: u16 = 0x8000;
pub const VIDEO_END: u16 = 0x8FFF;

/// The Invaders machine's I/O ports: 1–6 (index 0 unused).
pub const NUM_PORTS: u8 = 6;

/// The Invaders machine: RAM-backed 0000–3FFF map, a video-RAM region and
/// ports 1–6. Skeleton: no video timing, no IRQs, no shift register yet.
pub struct Invaders {
    ram: [u8; 0x4000],
    video: [u8; 0x1000],
    ports: [u8; NUM_PORTS as usize + 1],
}

impl Invaders {
    pub fn new() -> Self {
        Self::default()
    }

    /// Read I/O port `n` (1–6); unknown ports read as 0.
    pub fn read_port(&self, n: u8) -> u8 {
        if n == 0 || n > NUM_PORTS {
            0
        } else {
            self.ports[n as usize]
        }
    }

    /// Write I/O port `n` (1–6); writes to other ports are ignored.
    pub fn write_port(&mut self, n: u8, v: u8) {
        if n != 0 && n <= NUM_PORTS {
            self.ports[n as usize] = v;
        }
    }
}

impl Default for Invaders {
    fn default() -> Self {
        Self {
            ram: [0; 0x4000],
            video: [0; 0x1000],
            ports: [0; NUM_PORTS as usize + 1],
        }
    }
}

impl Bus for Invaders {
    fn read(&mut self, addr: u16) -> u8 {
        if (RAM_BASE..=RAM_END).contains(&addr) {
            self.ram[(addr - RAM_BASE) as usize]
        } else if (VIDEO_BASE..=VIDEO_END).contains(&addr) {
            self.video[(addr - VIDEO_BASE) as usize]
        } else {
            // Unmapped: open bus reads as 0 in this skeleton.
            0
        }
    }

    fn write(&mut self, addr: u16, value: u8) {
        if (RAM_BASE..=RAM_END).contains(&addr) {
            self.ram[(addr - RAM_BASE) as usize] = value;
        } else if (VIDEO_BASE..=VIDEO_END).contains(&addr) {
            self.video[(addr - VIDEO_BASE) as usize] = value;
        }
        // Writes to unmapped addresses are ignored.
    }
}

/// The 8080 CPU. M1a stub: registers and PC land with the opcode work (M2).
#[derive(Clone, Copy, Debug, Default)]
pub struct Cpu;

impl Cpu {
    pub fn new() -> Self {
        Self
    }

    /// Clear all CPU state (registers, PC, flags) to reset values.
    /// M1a stub: the state is already empty; M2 makes this meaningful.
    pub fn reset(&mut self) {
        *self = Self;
    }

    /// Fetch-decode-execute one instruction from `bus`; returns T-cycles
    /// consumed. M1a stub: executes nothing (M2), returns 0 cycles.
    pub fn step(&mut self, _bus: &mut dyn Bus) -> u8 {
        0
    }
}
