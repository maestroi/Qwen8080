//! M4: the CP/M boot machine — 64K of memory, the disk image(s) served
//! through the emulator's I/O ports (the `pc*` map in cpm/BIOS.ASM and
//! ARCHITECTURE.md), the cold-boot loader, and the headless run loop with
//! GOAL outcome 7's keys-file contract. Core logic never touches a terminal:
//! the tty side lives in the CLI.

use i8080_core::Bus;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::mkdisk::IMAGE_SIZE;

const SECTOR: usize = 128;
const SPT: usize = 26;
/// The 8" skew: logical sector l (0-based) sits at physical TRANS[l].
const TRANS: [u8; 26] = [
    1, 7, 13, 19, 25, 5, 11, 17, 23, 3, 9, 15, 21, 2, 8, 14, 20, 26, 6, 12, 18, 24, 4, 10, 16, 22,
];
/// Cold boot loads the whole system: CCP + BDOS + BIOS = 50 sectors.
const COLD_SECTORS: usize = 50;
const LOAD_BASE: usize = 0xE400;
/// Safety net against a guest that never reaches the prompt. It must sit
/// above the largest legitimate program: 8080EXM executes 2,919,050,698
/// instructions (the superzazu reference count), so M5's `8080EXM` run from
/// the prompt has to finish inside it.
// The real exercisers need far more than the old 3B: ZEXDOC/ZEXALL each ran
// to completion in ~52s headless release (measured, M11), i.e. several billion
// instructions — a 3B budget exhausted mid-program. 12B leaves >2x headroom
// over the measured runs and still bounds a runaway loop.
const BUDGET: u64 = 12_000_000_000;

// The emulator's I/O ports — cpm/BIOS.ASM's pc* equates, the only console
// and disk surface between the guest BIOS and this host side.
const P_COUT: u8 = 0x01;
const P_CIN: u8 = 0x02;
const P_CST: u8 = 0x03;
const P_DRV: u8 = 0x04;
const P_TRK: u8 = 0x05;
const P_SEC: u8 = 0x06;
const P_CMD: u8 = 0x07;
const P_DAT: u8 = 0x08;
const P_STA: u8 = 0x09;

/// One disk image, read and written in place (a sector write hits the file
/// at once, so a killed emulator loses nothing already written — GOAL).
struct Disk {
    file: File,
}

impl Disk {
    fn open(path: &Path) -> Result<Disk, String> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| format!("i8080: boot: {}: cannot read: {e}", path.display()))?;
        let len = file
            .metadata()
            .map(|m| m.len())
            .map_err(|e| format!("i8080: boot: {}: {e}", path.display()))?;
        if len != IMAGE_SIZE as u64 {
            return Err(format!(
                "i8080: boot: {}: {} bytes — not a {}-byte CP/M image (see i8080 mkdisk)",
                path.display(),
                len,
                IMAGE_SIZE
            ));
        }
        Ok(Disk { file })
    }

    fn sector_off(track: u8, sector: u8) -> Option<usize> {
        if !(1..=26).contains(&sector) || track > 76 {
            return None;
        }
        Some((track as usize * SPT + sector as usize - 1) * SECTOR)
    }

    fn read(&mut self, off: usize) -> Result<[u8; SECTOR], String> {
        self.file
            .seek(SeekFrom::Start(off as u64))
            .map_err(|e| format!("i8080: boot: disk read seek: {e}"))?;
        let mut b = [0u8; SECTOR];
        self.file
            .read_exact(&mut b)
            .map_err(|e| format!("i8080: boot: disk read: {e}"))?;
        Ok(b)
    }

    fn write(&mut self, off: usize, data: &[u8; SECTOR]) -> Result<(), String> {
        self.file
            .seek(SeekFrom::Start(off as u64))
            .map_err(|e| format!("i8080: boot: disk write seek: {e}"))?;
        self.file
            .write_all(data)
            .and_then(|()| self.file.flush())
            .map_err(|e| format!("i8080: boot: disk write: {e}"))
    }
}

/// The 64K machine: memory, the disks behind the port protocol, and the
/// console queue. `blocked` is set when the guest asked for console input
/// with nothing pending (the run loop then feeds keys or ends the session);
/// `quit` when Ctrl-] was seen (the tty loop only).
pub struct BootBus {
    mem: Vec<u8>,
    disks: Vec<Disk>,
    drive: usize,
    track: u8,
    sector: u8,
    writing: bool,
    sec: [u8; SECTOR],
    off: usize,
    err: bool,
    input: VecDeque<u8>,
    out: Vec<u8>,
    /// The headless keys schedule (GOAL outcome 7): CONIN consumes it,
    /// sleeping each event's delay, so a blocked console read never hands
    /// the guest a spurious 0.
    keys: Vec<Key>,
    ki: usize,
    /// The user is editing the console line (a Backspace / Ctrl-H was passed
    /// since the last line-ending key): the session withholds console idle
    /// (CONIN rolls back) so the edited line survives until Enter.
    pub editing: bool,
    /// This step's IN served the open bus (nothing buffered) — set by
    /// in_port, read by BootMachine::step for the editing rollback.
    idle_hit: bool,
    pub blocked: bool,
    /// CONsecutive console-idle reads: how many CONIN calls in a row hit the
    /// open bus (nothing buffered, no keys left). `blocked` is raised only at
    /// two, so the first idle of a bare-key flush is not mistaken for an idle
    /// prompt the run loop should wait on.
    consec_idle: u32,
    /// The line after an <ENDFILE>-ended one: `zf_arm` is set when a ^Z was
    /// passed and cleared by a line-ending key (<cr>/<lf>/^C) or by the flush
    /// itself; `zf_pending` counts ordinary bytes passed while armed. On the
    /// first console idle with a buffered line, the bus answers the <cr> the
    /// user's Enter would have sent — so ED's bare `E` (GOAL 6: "type a line,
    /// Ctrl-Z, then `E` to save") saves and exits, while the guest's fn-10
    /// line still ends only on a real CR (T3: paced typing without a ^Z never
    /// arms, so every key keeps waiting for its <cr>).
    zf_arm: bool,
    zf_pending: u32,
    pub quit: bool,
}

impl BootBus {
    pub fn new(image: &Path, second: Option<&Path>) -> Result<BootBus, String> {
        let mut disks = vec![Disk::open(image)?];
        if let Some(p) = second {
            disks.push(Disk::open(p)?);
        }
        Ok(BootBus {
            mem: vec![0u8; 65536],
            disks,
            drive: 0,
            track: 0,
            sector: 1,
            writing: false,
            sec: [0u8; SECTOR],
            off: 0,
            err: false,
            input: VecDeque::new(),
            out: Vec::new(),
            keys: Vec::new(),
            ki: 0,
            editing: false,
            idle_hit: false,
            blocked: false,
            consec_idle: 0,
            zf_arm: false,
            zf_pending: 0,
            quit: false,
        })
    }

    /// Cold boot, the way the hardware bootstrap does it: load the 50
    /// system sectors (skewed like all data — mkdisk's layout) into
    /// E400h..FD00h, put `JMP FA00h` (the BIOS cold-start vector) at 0,
    /// and let the CPU start at 0.
    pub fn cold_boot(&mut self) -> Result<(), String> {
        for s in 0..COLD_SECTORS {
            let (track, logical) = if s < 25 {
                (0u8, (s + 1) as u8)
            } else {
                (1u8, (s - 25) as u8)
            };
            let off = (track as usize * SPT + TRANS[logical as usize] as usize - 1) * SECTOR;
            let sec = self.disks[0].read(off)?;
            let base = LOAD_BASE + s * SECTOR;
            self.mem[base..base + SECTOR].copy_from_slice(&sec);
        }
        self.mem[0] = 0xC3; // JMP FA00h
        self.mem[1] = 0x00;
        self.mem[2] = 0xFA;
        Ok(())
    }

    pub fn push_input(&mut self, bytes: &[u8]) {
        self.input.extend(bytes.iter().copied());
        self.consec_idle = 0;
        self.note_input(bytes);
        // A Backspace (Ctrl-H) marks the session as editing (the guest must
        // not see console idle until the line is done); a line-ending key
        // (<cr>, <lf>, ^Z, Ctrl-C warm boot) clears it.
        if bytes.contains(&0x08) {
            self.editing = true;
        }
        if bytes.contains(&0x0D)
            || bytes.contains(&0x0A)
            || bytes.contains(&0x1A)
            || bytes.contains(&0x03)
        {
            self.editing = false;
        }
    }

    /// True when no key bytes are buffered for the guest (the tty run loop
    /// must not park on the key read while input is pending).
    pub fn input_is_empty(&self) -> bool {
        self.input.is_empty()
    }

    /// Track the <ENDFILE> arm state of every byte passed (the tty path and
    /// the headless schedule feed both count): ^Z arms, a line-ending key
    /// disarms, ordinary bytes while armed buffer a line to flush.
    fn note_input(&mut self, bytes: &[u8]) {
        for &b in bytes {
            match b {
                0x1A => {
                    self.zf_arm = true;
                    self.zf_pending = 0;
                }
                0x0D | 0x0A | 0x03 => {
                    self.zf_arm = false;
                    self.zf_pending = 0;
                }
                _ => {
                    if self.zf_arm {
                        self.zf_pending += 1;
                    }
                }
            }
        }
    }

    /// Install the headless keys schedule (empty for a tty session).
    pub fn set_keys(&mut self, keys: &[Key]) {
        self.keys = keys.to_vec();
        self.ki = 0;
    }

    /// True once every scheduled key event has been consumed.
    pub fn keys_done(&self) -> bool {
        self.ki >= self.keys.len()
    }

    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// Read the latched (drive, track, sector) into the transfer buffer.
    fn load_sector(&mut self) -> Result<(), ()> {
        let off = Disk::sector_off(self.track, self.sector).ok_or(())?;
        self.sec = self
            .disks
            .get_mut(self.drive)
            .ok_or(())?
            .read(off)
            .map_err(|_| ())?;
        Ok(())
    }

    /// Flush the transfer buffer to the latched sector's file position.
    fn store_sector(&mut self) -> Result<(), ()> {
        let off = Disk::sector_off(self.track, self.sector).ok_or(())?;
        self.disks
            .get_mut(self.drive)
            .ok_or(())?
            .write(off, &self.sec)
            .map_err(|_| ())
    }
}

impl Bus for BootBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem[addr as usize] = v;
    }
    fn in_port(&mut self, port: u8) -> u8 {
        match port {
            P_CIN => {
                if self.input.is_empty() && self.ki < self.keys.len() {
                    let delay = self.keys[self.ki].0;
                    let bytes = self.keys[self.ki].1.clone();
                    self.ki += 1;
                    std::thread::sleep(std::time::Duration::from_millis(delay));
                    self.input.extend(bytes.iter().copied());
                    self.note_input(&bytes);
                }
                match self.input.pop_front() {
                    Some(c) => {
                        self.consec_idle = 0;
                        c
                    }
                    None => {
                        // Nothing buffered. The line after an <ENDFILE>-ended
                        // one with characters passed since flushes on this
                        // idle: answer the <cr> the user's Enter would have
                        // sent (ED's bare `E` saves — GOAL 6), one-shot, and
                        // never while editing (the T2/Backspace withholding).
                        // Otherwise the open bus (0FFh, NOT 00h): BDOS treats
                        // it as console-idle — fn 10's readn0 keeps waiting
                        // (T3: a line ends only on a real CR/^Z/^C), fn 1's
                        // conech waits for a real one. `blocked` is raised
                        // only at two consecutive idles, so the flush is not
                        // mistaken for an idle prompt the run loop should
                        // wait on. While the session is editing, step() rolls
                        // this CONIN back — the open bus is never seen.
                        if self.zf_arm && self.zf_pending > 0 && !self.editing {
                            self.zf_arm = false;
                            self.zf_pending = 0;
                            self.consec_idle = 0;
                            0x0D
                        } else {
                            self.idle_hit = true;
                            self.consec_idle += 1;
                            self.blocked = self.consec_idle >= 2;
                            0xFF
                        }
                    }
                }
            }
            P_CST => {
                // Only an already-fed key is "ready": a scheduled-but-unfed
                // key must NOT show up here, or CP/M's break$key poll (fn 11)
                // would consume and echo the first character of the next
                // command. Scheduled keys arrive via P_CIN when the guest
                // blocks on CONIN.
                if self.input.is_empty() {
                    0
                } else {
                    0xFF
                }
            }
            P_DAT => {
                let b = self.sec[self.off.min(SECTOR - 1)];
                self.off += 1;
                b
            }
            P_STA => {
                let e = self.err;
                self.err = false;
                e as u8
            }
            _ => 0xFF,
        }
    }
    fn out_port(&mut self, port: u8, v: u8) {
        match port {
            P_COUT => self.out.push(v),
            P_DRV => self.drive = (v & 3) as usize,
            P_TRK => self.track = v,
            P_SEC => self.sector = v,
            P_CMD => {
                self.err = false;
                self.off = 0;
                self.writing = v != 0;
                if !self.writing && self.load_sector().is_err() {
                    self.err = true;
                    self.sec = [0u8; SECTOR];
                }
            }
            P_DAT if self.writing => {
                if self.off < SECTOR {
                    self.sec[self.off] = v;
                }
                self.off += 1;
                if self.off == SECTOR && self.store_sector().is_err() {
                    self.err = true;
                }
            }
            _ => {}
        }
    }
}

/// The whole machine: CPU + bus, with the instruction budget.
pub struct BootMachine {
    pub cpu: i8080_core::Cpu,
    pub bus: BootBus,
    steps: u64,
}

impl BootMachine {
    /// Open the image(s), cold-boot the system on the 8080 core.
    pub fn new(image: &Path, second: Option<&Path>) -> Result<BootMachine, String> {
        Self::new_with_kind(image, second, i8080_core::CpuKind::I8080)
    }

    /// The same cold boot on the selected core (M11: `boot --cpu z80` — the
    /// Z80 core runs the 8080 system unchanged; the flag selects `CpuKind`
    /// exactly as `cpm --cpu` does).
    pub fn new_with_kind(
        image: &Path,
        second: Option<&Path>,
        kind: i8080_core::CpuKind,
    ) -> Result<BootMachine, String> {
        let mut bus = BootBus::new(image, second)?;
        bus.cold_boot()?;
        Ok(BootMachine {
            cpu: i8080_core::Cpu::with_kind(kind),
            bus,
            steps: 0,
        })
    }

    /// One instruction; Err when the budget is exhausted. While the session
    /// is editing (a Backspace was passed), a CONIN that hit the open bus is
    /// rolled back: the guest blocks and re-executes it when a real key
    /// arrives, so console idle never ends an edited line.
    pub fn step(&mut self) -> Result<(), String> {
        let pc0 = self.cpu.pc();
        self.bus.idle_hit = false;
        self.cpu.step(&mut self.bus);
        if self.bus.editing && self.bus.idle_hit {
            self.cpu.set_pc(pc0);
        }
        self.steps += 1;
        if self.steps >= BUDGET {
            return Err("i8080: boot: instruction budget exhausted".into());
        }
        Ok(())
    }

    /// A live session keeps its budget: input activity resets the counter.
    pub fn note_activity(&mut self) {
        self.steps = 0;
    }
}

/// One keys-file event: a delay in ms, then the bytes to type (GOAL outcome
/// 7: "<delay-ms> <text>", empty text = Enter, ^C/^Z/^] = control keys).
pub type Key = (u64, Vec<u8>);

/// Parse a keys file: one event per line.
pub fn parse_keys_file(path: &Path) -> Result<Vec<Key>, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("i8080: boot: {}: cannot read: {e}", path.display()))?;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            continue;
        }
        let (delay_s, rest) = line.split_once(' ').ok_or_else(|| {
            format!(
                "i8080: boot: {}: line {}: expected '<delay-ms> <text>'",
                path.display(),
                i + 1
            )
        })?;
        let delay: u64 = delay_s.parse().map_err(|_| {
            format!(
                "i8080: boot: {}: line {}: delay is not a number: '{delay_s}'",
                path.display(),
                i + 1
            )
        })?;
        let bytes = if rest.is_empty() {
            vec![0x0D] // empty text = Enter
        } else if rest.starts_with('^') && rest.len() >= 2 {
            vec![rest.as_bytes()[1].to_ascii_uppercase() & 0x1F]
        } else {
            rest.as_bytes().to_vec()
        };
        out.push((delay, bytes));
    }
    Ok(out)
}

/// The headless run (GOAL outcome 7): step the machine, print every console
/// byte to `sink`, and stop when `until` appears in the output — but only in
/// the output produced AFTER the keys are exhausted: the last Enter that
/// terminates a command line is consumed before the command runs, so
/// matching an earlier prompt (the boot's own `A>`) would end the session
/// before the program executes. The bus feeds the key schedule itself
/// (sleeping each event's delay inside the blocked CONIN), so the guest never
/// sees a spurious 0. Console input ending before `until` is an error; so is
/// the budget.
///
/// `until` None (the fixb contract): no stop string — play the whole keys
/// file and end when the guest asks for console input with nothing left
/// (`blocked`, which only happens once every key is consumed): the session
/// is over at the prompt, exit 0.
pub fn run_headless(
    m: &mut BootMachine,
    until: Option<&str>,
    keys: &[Key],
    sink: &mut impl Write,
) -> Result<(), String> {
    m.bus.set_keys(keys);
    // Output seen since the last key event was fed — the only place `until`
    // matches (a prompt the boot printed before the keys does not count).
    let mut post = String::new();
    loop {
        m.step()?;
        let out = m.bus.take_output();
        if !out.is_empty() {
            sink.write_all(&out)
                .map_err(|e| format!("i8080: boot: write error: {e}"))?;
            if m.bus.keys_done() {
                post.push_str(&String::from_utf8_lossy(&out));
            }
        }
        if m.bus.keys_done() {
            match until {
                Some(u) if post.contains(u) => return Ok(()),
                None if m.bus.blocked => return Ok(()),
                _ => {}
            }
        }
        if m.bus.blocked {
            m.bus.blocked = false;
            return Err(match until {
                Some(u) => format!("i8080: boot: did not reach '{u}'"),
                None => "i8080: boot: console ended before the keys".to_string(),
            });
        }
    }
}
