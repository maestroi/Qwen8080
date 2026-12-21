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

use crate::mkdisk::{HD_IMAGE_SIZE, IMAGE_SIZE};

const SECTOR: usize = 128;
const SPT: usize = 26; // 8" sectors per track
const HD_SPT: usize = 128; // hard-disk sectors per track (z80pack-hd)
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

/// The idle stretch that ends an until=None headless session: this many
/// consecutive console-idle polls with no console output, no disk activity
/// and no input in between. The guest's prompt-wait loop polls the console
/// every few hundred steps forever; any real work (output, a disk read, a
/// key) resets the stretch — so the session ends when the guest is truly
/// waiting at its prompt, not mid-output (M2: BBC BASIC's line reader echoes
/// a line's terminator between its own idle polls; ending on two idles cut
/// `*BYE` off before it ran). 1000 polls is well under a millisecond of
/// guest time at host speed — imperceptible, and far beyond any mid-output
/// poll cluster.
const IDLE_STRETCH: u32 = 1000;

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
/// IN: the geometry of the latched drive (cpm/HDBIOS.ASM's pgeo — the
/// hard-disk BIOS's seldsk): 0 = 8" image, 1 = hard-disk image, 0FFh = no
/// disk on that drive. The 8" BIOS never reads it.
const P_GEO: u8 = 0x0A;

/// One disk image, read and written in place (a sector write hits the file
/// at once, so a killed emulator loses nothing already written — GOAL).
/// `Mem` is the M2a `basic` machine without an image: the system image
/// lives in a Vec and writes stay in RAM (saved programs are lost on exit).
enum Disk {
    File(File),
    Mem(Vec<u8>),
}

/// One mounted drive: the image and its kind (M4c: `boot` takes either
/// image kind on A: and B: — the kind decides the sector geometry).
struct Drive {
    disk: Disk,
    hd: bool,
}

impl Disk {
    /// Open an image of either kind (M4c: the 8" 256,256-byte and the
    /// hard-disk 4,177,920-byte); any other size is a one-line Err.
    fn open(path: &Path) -> Result<(Disk, bool), String> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| format!("i8080: boot: {}: cannot read: {e}", path.display()))?;
        let len = file
            .metadata()
            .map(|m| m.len())
            .map_err(|e| format!("i8080: boot: {}: {e}", path.display()))?;
        let hd = len == HD_IMAGE_SIZE as u64;
        if len != IMAGE_SIZE as u64 && !hd {
            return Err(format!(
                "i8080: boot: {}: {} bytes — not a {}- or {}-byte CP/M image (see i8080 mkdisk)",
                path.display(),
                len,
                IMAGE_SIZE,
                HD_IMAGE_SIZE
            ));
        }
        Ok((Disk::File(file), hd))
    }

    /// The in-memory image (M2a): must be exactly one system image.
    fn mem(image: Vec<u8>) -> Result<Disk, String> {
        if image.len() != IMAGE_SIZE {
            return Err(format!(
                "i8080: boot: in-memory image is {} bytes — not a {}-byte CP/M image",
                image.len(),
                IMAGE_SIZE
            ));
        }
        Ok(Disk::Mem(image))
    }

    fn read(&mut self, off: usize) -> Result<[u8; SECTOR], String> {
        let mut b = [0u8; SECTOR];
        match self {
            Disk::File(file) => {
                file.seek(SeekFrom::Start(off as u64))
                    .map_err(|e| format!("i8080: boot: disk read seek: {e}"))?;
                file.read_exact(&mut b)
                    .map_err(|e| format!("i8080: boot: disk read: {e}"))?;
            }
            Disk::Mem(m) => {
                if off + SECTOR > m.len() {
                    return Err("i8080: boot: disk read past the image".into());
                }
                b.copy_from_slice(&m[off..off + SECTOR]);
            }
        }
        Ok(b)
    }

    fn write(&mut self, off: usize, data: &[u8; SECTOR]) -> Result<(), String> {
        match self {
            Disk::File(file) => {
                file.seek(SeekFrom::Start(off as u64))
                    .map_err(|e| format!("i8080: boot: disk write seek: {e}"))?;
                file.write_all(data)
                    .and_then(|()| file.flush())
                    .map_err(|e| format!("i8080: boot: disk write: {e}"))
            }
            Disk::Mem(m) => {
                if off + SECTOR > m.len() {
                    return Err("i8080: boot: disk write past the image".into());
                }
                m[off..off + SECTOR].copy_from_slice(data);
                Ok(())
            }
        }
    }
}

impl Drive {
    /// The offset of the latched (track, sector) in this drive's image —
    /// the guest translates the 8" skew itself (sectran), so the port
    /// carries the physical sector on both kinds (M4c: the hard disk has
    /// no skew; 128 sectors x 255 tracks).
    fn sector_off(&self, track: u8, sector: u8) -> Option<usize> {
        if self.hd {
            if !(1..=HD_SPT as u8).contains(&sector) || track > 254 {
                return None;
            }
            Some((track as usize * HD_SPT + sector as usize - 1) * SECTOR)
        } else {
            if !(1..=SPT as u8).contains(&sector) || track > 76 {
                return None;
            }
            Some((track as usize * SPT + sector as usize - 1) * SECTOR)
        }
    }
}

/// The 64K machine: memory, the disks behind the port protocol, and the
/// console queue. `blocked` is set when the guest asked for console input
/// with nothing pending, every scheduled key is consumed, and the guest has
/// been idle on its console for a sustained stretch (IDLE_STRETCH
/// consecutive console-idle polls with no output, no disk and no input in
/// between — the stretch is what tells "waiting at its prompt" from "mid-
/// output", M2); the run loop then ends the session, the tty loop feeds
/// keys instead. `quit` when Ctrl-] was seen or the guest's warm boot ended
/// the session (T4: the `basic` machine's `*BYE`).
pub struct BootBus {
    mem: Vec<u8>,
    disks: Vec<Drive>,
    /// M4c: drive A: is the hard-disk kind — the emulator loads the
    /// hard-disk system itself (cold and warm boot; the image has no
    /// system tracks). False on the 8" boot, whose wboot reloads the
    /// system from the disk's own tracks.
    hd: bool,
    /// The hard-disk system (mkdisk::hd_system_bytes), kept for the warm
    /// boot's reload; empty on the 8" boot.
    hd_system: Vec<u8>,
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
    /// The schedule's wall-clock deadlines (GOAL outcome 7's "<delay-ms>" is
    /// real time): `due[i]` is when event i may be typed, measured from
    /// `set_keys`. The `basic` machine's status feeds gate on these (a
    /// polling guest must not see a key before its delay has elapsed — BBC
    /// BASIC's OSWRCH polls the keyboard while it prints the sign-on, and an
    /// ungated feed would let the sign-on swallow the keys meant for the
    /// line reader). Empty for the tty sessions and the `boot` schedule
    /// (which sleeps each event's delay inside the blocked CONIN instead).
    due: Vec<std::time::Instant>,
    /// The guest polls console status instead of blocking (BBC BASIC's
    /// INKEY: BDOS fn 6 checks status before reading, so a scheduled key
    /// must show up as "ready" when its delay arrives). The `boot` sessions
    /// keep the T2 rule — status only for already-fed input, so CP/M's
    /// break poll never sees a scheduled-but-unfed key. Set by the M2a
    /// `basic` machine (basic.rs); false everywhere else.
    pub feed_on_status: bool,
    /// The user is editing the console line (a Backspace / Ctrl-H was passed
    /// since the last line-ending key): the session withholds console idle
    /// (CONIN rolls back) so the edited line survives until Enter.
    pub editing: bool,
    /// T4: a genuine warm boot ends the session instead of reloading the
    /// system — set by the M2a `basic` machine (BBC BASIC's `*BYE` = the
    /// DIST BYE entry = REBOOT = RST 0; GOAL outcome 2 as restored by the
    /// operator in 552d9cb: the emulator leaves back at the host shell, the
    /// embedded CP/M is an implementation detail). False everywhere else, so
    /// `boot`'s ^C warm boot still reloads CP/M to a second `A>` (cpm04).
    pub wboot_exit: bool,
    /// This step's IN served the open bus (nothing buffered) — set by
    /// in_port, read by BootMachine::step for the editing rollback.
    idle_hit: bool,
    pub blocked: bool,
    /// CONsecutive console-idle reads: how many CONIN/status polls in a row
    /// hit the open bus with nothing buffered. Output, disk activity and
    /// input reset it; `blocked` is raised only at IDLE_STRETCH, so the
    /// stretch means "the guest is waiting at its prompt", not "two idles
    /// happened mid-output" (M2).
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
        let (disk, hd) = Disk::open(image)?;
        let mut disks = vec![Drive { disk, hd }];
        if let Some(p) = second {
            let (disk, hd) = Disk::open(p)?;
            disks.push(Drive { disk, hd });
        }
        Ok(BootBus::from_disks(disks))
    }

    /// The M2a `basic` machine without an image: the system image lives in
    /// RAM (writes stay in RAM — saved programs are lost on exit, GOAL).
    pub fn new_mem(image: Vec<u8>) -> Result<BootBus, String> {
        Ok(BootBus::from_disks(vec![Drive {
            disk: Disk::mem(image)?,
            hd: false,
        }]))
    }

    fn from_disks(disks: Vec<Drive>) -> BootBus {
        let hd = disks[0].hd;
        BootBus {
            mem: vec![0u8; 65536],
            disks,
            hd,
            hd_system: Vec::new(),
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
            due: Vec::new(),
            feed_on_status: false,
            editing: false,
            wboot_exit: false,
            idle_hit: false,
            blocked: false,
            consec_idle: 0,
            zf_arm: false,
            zf_pending: 0,
            quit: false,
        }
    }

    /// The page-zero BDOS vector — BIOS.ASM's gocpm ("jmp wboot at 0, jmp
    /// bdos at 5"): mem[5] = JMP EC06h, the BDOS entry the system's own
    /// cold boot sets when the BIOS runs. A machine entered directly at a
    /// program (M2a `basic`: no CCP, no BIOS cold start) needs it host-side,
    /// or the program's `CALL 0005` lands in the zero sled.
    pub fn set_bdos_vector(&mut self) {
        self.mem[5] = 0xC3; // JMP
        self.mem[6] = 0x06; // EC06h — the BDOS entry (ccp+806h)
        self.mem[7] = 0xEC;
    }

    /// Cold boot, the way the hardware bootstrap does it. The 8" boot loads
    /// the 50 system sectors (skewed like all data — mkdisk's layout) into
    /// E400h..FD00h; the hard-disk boot (M4c) has no system tracks — the
    /// emulator loads CP/M itself: the system (CCP/BDOS/HDBIOS, 7168 bytes
    /// filling E400h..FFFFh) straight into memory, kept for the warm
    /// boot's reload. Either way `JMP FA00h` (the BIOS cold-start vector)
    /// goes at 0 and the CPU starts there.
    pub fn cold_boot(&mut self) -> Result<(), String> {
        if self.hd {
            let sys = crate::mkdisk::hd_system_bytes();
            self.mem[LOAD_BASE..LOAD_BASE + sys.len()].copy_from_slice(&sys);
            self.hd_system = sys;
        } else {
            for s in 0..COLD_SECTORS {
                let (track, logical) = if s < 25 {
                    (0u8, (s + 1) as u8)
                } else {
                    (1u8, (s - 25) as u8)
                };
                let off = (track as usize * SPT + TRANS[logical as usize] as usize - 1) * SECTOR;
                let sec = self.disks[0].disk.read(off)?;
                let base = LOAD_BASE + s * SECTOR;
                self.mem[base..base + SECTOR].copy_from_slice(&sec);
            }
        }
        self.mem[0] = 0xC3; // JMP FA00h
        self.mem[1] = 0x00;
        self.mem[2] = 0xFA;
        Ok(())
    }

    /// The warm-boot jump target at 0001h — the address half of the JMP the
    /// cold boot leaves at 0 (`JMP FA00h`, the BIOS). FA00h means the vector
    /// is unhooked and an execution at 0 is a genuine warm boot. $EXEC (the
    /// indirect command processor) hooks 0001h to its `loop` so a child
    /// transient's `jp 0` returns to the next command instead of reloading
    /// the system — M5a-6: the reload must be skipped then, or it wipes
    /// $EXEC's relocated image and BDOS trampoline out of E400h..FFFFh.
    pub fn wboot_target(&self) -> u16 {
        u16::from(self.mem[1]) | (u16::from(self.mem[2]) << 8)
    }

    /// True while the vector at 0 points at a genuine BIOS warm entry:
    /// FA00h (the cold vector) or FA03h (`wboote` — the value gocpm
    /// leaves there after every boot). A hooked WBOOT+1 ($EXEC's `loop`)
    /// points anywhere else.
    pub fn wboot_live(&self) -> bool {
        matches!(self.wboot_target(), 0xFA00 | 0xFA03)
    }

    /// M4c's warm boot: restore the system the emulator loaded itself —
    /// the hard disk has no system tracks for wboot to reload (GOAL: "the
    /// emulator loads CP/M itself on cold and warm boot"). No-op on the
    /// 8" boot, whose wboot reads the system from the disk.
    pub fn restore_system(&mut self) {
        if self.hd && !self.hd_system.is_empty() {
            let n = self.hd_system.len();
            self.mem[LOAD_BASE..LOAD_BASE + n].copy_from_slice(&self.hd_system);
        }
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

    /// Install the headless keys schedule (empty for a tty session), with
    /// each event's wall-clock deadline (the delays are cumulative real time
    /// from now — GOAL outcome 7's "<delay-ms>").
    pub fn set_keys(&mut self, keys: &[Key]) {
        self.keys = keys.to_vec();
        self.ki = 0;
        let mut t = std::time::Instant::now();
        self.due = keys
            .iter()
            .map(|(ms, _)| {
                t += std::time::Duration::from_millis(*ms);
                t
            })
            .collect();
    }

    /// True once every scheduled key event has been consumed.
    pub fn keys_done(&self) -> bool {
        self.ki >= self.keys.len()
    }

    /// Disk activity: the guest is doing I/O, not waiting on the console —
    /// it breaks the idle stretch (M2: a warm boot's sector loads must not
    /// inherit the stretch that ended at the prompt).
    fn note_disk_activity(&mut self) {
        self.consec_idle = 0;
        self.blocked = false;
    }

    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// Side-effect-free debugger memory inspection. This reads the 64K RAM
    /// directly and never goes through the emulated I/O ports.
    pub fn peek_memory(&self, addr: u16, len: usize) -> Result<Vec<u8>, String> {
        let start = addr as usize;
        let end = start
            .checked_add(len)
            .ok_or_else(|| format!("memory range {addr:04X}h+{len} overflows"))?;
        if end > self.mem.len() {
            return Err(format!(
                "memory range {addr:04X}h+{len} is outside the 64K address space"
            ));
        }
        Ok(self.mem[start..end].to_vec())
    }

    /// Direct debugger memory write; it does not trigger any peripheral
    /// side effect. Address bounds are checked before the write.
    pub fn poke_memory(&mut self, addr: u16, bytes: &[u8]) -> Result<(), String> {
        let start = addr as usize;
        let end = start
            .checked_add(bytes.len())
            .ok_or_else(|| format!("memory range {addr:04X}h+{} overflows", bytes.len()))?;
        if end > self.mem.len() {
            return Err(format!(
                "memory range {addr:04X}h+{} is outside the 64K address space",
                bytes.len()
            ));
        }
        self.mem[start..end].copy_from_slice(bytes);
        Ok(())
    }

    /// Feed the next scheduled key event (sleeping its delay) when the
    /// input buffer is empty and the schedule is not exhausted.
    fn feed_next_key(&mut self) {
        if self.input.is_empty() && self.ki < self.keys.len() {
            let delay = self.keys[self.ki].0;
            let bytes = self.keys[self.ki].1.clone();
            self.ki += 1;
            std::thread::sleep(std::time::Duration::from_millis(delay));
            self.input.extend(bytes.iter().copied());
            self.note_input(&bytes);
        }
    }

    /// Feed the next scheduled key event whose wall-clock delay has elapsed
    /// (no sleep — the delay is real time; the guest's polls bridge the gap).
    /// The `basic` machine's console surface: BBC BASIC polls status while it
    /// prints (OSWRCH checks the keyboard), and an ungated feed would let the
    /// sign-on consume the keys meant for the line reader — the sign-on is
    /// instant in step time, the typing arrives when its delay says (GOAL
    /// outcome 7). The `boot` sessions keep the sleep-and-feed rule inside
    /// the blocked CONIN (T2).
    fn feed_due_key(&mut self) {
        if self.input.is_empty() && self.ki < self.keys.len() {
            if let Some(&t) = self.due.get(self.ki) {
                if std::time::Instant::now() >= t {
                    let bytes = self.keys[self.ki].1.clone();
                    self.ki += 1;
                    self.input.extend(bytes.iter().copied());
                    self.note_input(&bytes);
                }
            }
        }
    }

    /// Read the latched (drive, track, sector) into the transfer buffer.
    fn load_sector(&mut self) -> Result<(), ()> {
        let d = self.disks.get_mut(self.drive).ok_or(())?;
        let off = d.sector_off(self.track, self.sector).ok_or(())?;
        self.sec = d.disk.read(off).map_err(|_| ())?;
        Ok(())
    }

    /// Flush the transfer buffer to the latched sector's file position.
    fn store_sector(&mut self) -> Result<(), ()> {
        let d = self.disks.get_mut(self.drive).ok_or(())?;
        let off = d.sector_off(self.track, self.sector).ok_or(())?;
        d.disk.write(off, &self.sec).map_err(|_| ())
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
                if self.feed_on_status {
                    self.feed_due_key();
                } else {
                    self.feed_next_key();
                }
                match self.input.pop_front() {
                    Some(c) => {
                        self.consec_idle = 0;
                        // A real character: the guest is active, not waiting.
                        self.blocked = false;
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
                            self.blocked = false;
                            0x0D
                        } else {
                            self.idle_hit = true;
                            self.consec_idle += 1;
                            // The fixb contract: `blocked` ends a session only
                            // once every scheduled key is consumed — a guest
                            // waiting at its prompt while a delayed key has not
                            // arrived keeps waiting (M2: after *BYE's warm boot
                            // the CCP's CONIN idles between scheduled keys, and
                            // ending there is the "console ended before the
                            // keys" error, not a clean session). Sessions
                            // without a schedule (tty, boot headless — whose
                            // CONIN sleeps and feeds instead) are unaffected:
                            // keys_done() holds there too. The stretch (not
                            // two idles) is what makes it "waiting": M2's
                            // trace showed the line reader's terminator echo
                            // sitting between two idle polls of its own.
                            self.blocked = self.consec_idle >= IDLE_STRETCH && self.keys_done();
                            0xFF
                        }
                    }
                }
            }
            P_CST => {
                // Only an already-fed key is "ready" — unless the guest
                // polls status for input (M2a `basic`: BBC BASIC's INKEY
                // reads via fn 6's status check, so the schedule feeds
                // here too — gated on each event's wall-clock delay, so
                // the sign-on's own keyboard poll cannot swallow the keys
                // meant for the line reader). A scheduled-but-unfed key
                // must NOT show up in the `boot` sessions' break poll
                // (fn 11), or CP/M's polling would consume and echo the
                // first character of the next command; scheduled keys
                // arrive via P_CIN when the guest blocks on CONIN.
                if self.feed_on_status {
                    self.feed_due_key();
                }
                let r = if self.input.is_empty() { 0 } else { 0xFF };
                if self.feed_on_status
                    && !self.keys.is_empty()
                    && self.keys_done()
                    && self.input.is_empty()
                {
                    // Keys exhausted and the guest polls for input: count
                    // the idle toward `blocked` like a CONIN idle does —
                    // BBC BASIC's line reader polls status and never blocks
                    // on CONIN, so without this the until=None run would
                    // spin to the budget instead of ending at the prompt.
                    self.consec_idle += 1;
                    self.blocked = self.consec_idle >= IDLE_STRETCH;
                }
                r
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
            P_GEO => match self.disks.get(self.drive) {
                // M4c: the hard-disk BIOS's seldsk asks the geometry of
                // the drive it just latched (OUT pdrv) — 0 = 8" image,
                // 1 = hard-disk image, 0FFh = no disk on that drive.
                Some(d) => u8::from(d.hd),
                None => 0xFF,
            },
            _ => 0xFF,
        }
    }
    fn out_port(&mut self, port: u8, v: u8) {
        match port {
            P_COUT => {
                self.out.push(v);
                // Console output is guest activity: it breaks the idle
                // stretch (M2: the line reader echoes a line's terminator
                // between its own idle polls — ending the session on two
                // idles there cut `*BYE` off before it ran).
                self.consec_idle = 0;
                self.blocked = false;
            }
            P_DRV => {
                self.drive = (v & 3) as usize;
                self.note_disk_activity();
            }
            P_TRK => {
                self.track = v;
                self.note_disk_activity();
            }
            P_SEC => {
                self.sector = v;
                self.note_disk_activity();
            }
            P_CMD => {
                self.note_disk_activity();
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

    /// The M2a `basic` machine with no image: a blank CP/M system image in
    /// RAM (mkdisk's layout), cold-booted, on the selected core.
    pub fn new_mem(kind: i8080_core::CpuKind) -> Result<BootMachine, String> {
        let mut bus = BootBus::new_mem(crate::mkdisk::build_image())?;
        bus.cold_boot()?;
        Ok(BootMachine {
            cpu: i8080_core::Cpu::with_kind(kind),
            bus,
            steps: 0,
        })
    }

    /// Load a .COM program at 0100h (the way the CCP loads one) — M2a's
    /// `basic` enters the embedded BBC BASIC this way. A program that does
    /// not fit in the TPA is a one-line Err, never a panic.
    pub fn load_com(&mut self, code: &[u8]) -> Result<(), String> {
        if code.is_empty() || code.len() > LOAD_BASE - 0x100 {
            return Err(format!(
                "i8080: boot: program is {} bytes — it does not fit in the TPA (max {})",
                code.len(),
                LOAD_BASE - 0x100
            ));
        }
        self.bus.mem[0x100..0x100 + code.len()].copy_from_slice(code);
        Ok(())
    }

    /// Start the CPU at the loaded program's 0100h entry (the cold-boot
    /// vector at 0 stays for the warm boot a program's exit jumps to).
    pub fn enter_program(&mut self) {
        self.cpu.set_pc(0x100);
    }

    /// M3a: run BDOS fn 13 (reset disk system) — the call the CCP's init
    /// makes at startup (`mvi c,initf! jmp bdos`, OS2CCP.ASM). It fills the
    /// per-disk state every disk op needs: `selectdisk` copies the DPH
    /// addresses (cdrmaxa..alloca) and the disk parameter block
    /// (`sectpt`..offset), and `initialize` zeroes the allocation vector and
    /// homes the drive. A machine entered straight at a program (the M2a
    /// `basic` path) skips the BIOS cold start and the CCP, so without this
    /// `sectpt` stays 0 and `seek`'s track loop (OS3BDOS's seek1) adds a
    /// zero stride forever — BBC BASIC's SAVE spins to the budget. The call
    /// runs from a trampoline at 0100h: a scratch stack at 0400h for the
    /// call's own pushes (left under the program it would have BBC's first
    /// CALL push through its code at 03FFh), then SP=0 and zeroed A–L
    /// handed back — the reset state a directly-entered program starts in
    /// (fn 13's epilogue leaves C=0FFh/E=03Fh, and BBC's entry chain
    /// misbehaves on them: RUN answers "Mistake"). `load_com` puts the
    /// program over the trampoline after.
    pub fn init_bdos_disk(&mut self) -> Result<(), String> {
        let tramp: [u8; 18] = [
            0x31, 0x00, 0x04, // LXI SP,0400h — scratch stack for the call
            0x0E, 0x0D, // MVI C,0Dh — BDOS fn 13
            0xCD, 0x05, 0x00, // CALL 0005h — returns to 0108
            0x31, 0x00, 0x00, // LXI SP,0000h — the cold-boot SP the program inherits
            0xAF, // XOR A
            0x47, // LD B,A
            0x4F, // LD C,A
            0x52, // LD D,A
            0x5B, // LD E,A
            0x67, // LD H,A
            0x6F, // LD L,A
        ];
        self.bus.mem[0x100..0x100 + tramp.len()].copy_from_slice(&tramp);
        self.cpu.set_pc(0x100);
        for _ in 0..50_000_000 {
            self.step()?;
            // Exit only at 0112h, after fn 13's RET (0108h), the SP reset
            // (0108h–010Ah) and the register zeroing (010Bh–0111h): a `>=`
            // check matches the BDOS entry (EC06h) and exits before fn 13
            // runs, a 0108h range exits before the resets.
            if self.cpu.pc() == 0x112 {
                return Ok(());
            }
        }
        Err("i8080: boot: BDOS disk init (fn 13) did not return".into())
    }

    /// One instruction; Err when the budget is exhausted. While the session
    /// is editing (a Backspace was passed), a CONIN that hit the open bus is
    /// rolled back: the guest blocks and re-executes it when a real key
    /// arrives, so console idle never ends an edited line.
    pub fn step(&mut self) -> Result<(), String> {
        let pc0 = self.cpu.pc();
        if self.bus.wboot_exit && ((pc0 == 0 && self.bus.wboot_live()) || pc0 == 0xFA03) {
            // T4: the `basic` machine's warm boot ends the session — the
            // guest's RST 0 (BBC BASIC's `*BYE`) must leave the emulator back
            // at the host shell (GOAL outcome 2 as restored in 552d9cb), not
            // reload the embedded CP/M to its `A>` prompt. Same two entries as
            // the M5a-6 gate below: pc==0 with a live vector (FA00h/FA03h —
            // a hooked WBOOT+1 is not a warm boot) and pc==FA03 entered
            // directly. `quit` is the tty loop's end flag; the headless run
            // ends Ok on it too (run_headless).
            self.bus.quit = true;
            return Ok(());
        }
        if self.bus.hd && (pc0 == 0xFA03 || (pc0 == 0 && self.bus.wboot_live())) {
            // M4c/M5a-6: the HD warm boot — the hard disk has no system
            // tracks, so the emulator restores the system it loaded itself
            // before the guest re-enters the CCP. Two entries: pc==0 with a
            // live vector (FA00h on the cold edge, FA03h `wboote` after
            // gocpm has rewritten it once — the old `== FA00h` gate went
            // dead at that first rewrite, so no warm boot ever restored
            // again and the HI-TECH chain's stack-clobbered CCP survived
            // into the next entry: the NOP-sled endgame), and pc==FA03
            // entered directly — $EXEC's doexit restores WBOOT+1 and
            // `jp (hl)` there without ever passing 0. Skipped at pc==0
            // when WBOOT+1 is hooked: a transient exiting back into
            // $EXEC's `loop` (the indirect command file), where a reload
            // would wipe $EXEC's relocated image and trampoline (M5a-6).
            self.bus.restore_system();
        }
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
/// (`blocked`: every key consumed AND a sustained idle stretch — IDLE_STRETCH
/// console-idle polls with no output, disk or input in between, so the guest
/// is at its prompt, not mid-output — M2): the session is over, exit 0.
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
            // Sink write errors are ignored by design (the cpm path's rule,
            // main.rs): a closed stdout — `grep -q` exiting on the sign-on —
            // is the shell's problem; the guest session and its disk work
            // are the product.
            let _ = sink.write_all(&out);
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
        if m.bus.quit {
            // T4: the guest's warm boot ended the session (basic's *BYE —
            // GOAL outcome 2 restored: back at the shell, on a clean line).
            return Ok(());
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
