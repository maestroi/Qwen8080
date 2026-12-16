//! M5a-3 — page-0/host-guest agreement on the `boot` machine, and the
//! instruction bug behind the compile chain's "Not enough memory to run.".
//!
//! The page-0 divergence NOTES recorded was a probe artifact (a BDOS-clobbered
//! H printed after a CALL — see PROBE25's re-LHLD); the guest reads word@6=EC06
//! correctly. The real blocker was in the Z80 core: DD/FD E3 (EX (SP),ix) fell
//! into the PUSH-ix branch, so the HI-TECH C driver's call trampoline (6000h:
//! `FD E3` ... `FD E9`) jumped through a leftover IY into the heap. These
//! checks pin the machine's memory from the host side (page zero / word@6, the
//! loaded system image, the BDOS-call loops) and the EX (SP),ix/iy ground
//! truth. Red on the E3 bug; green once it swaps.

use i8080_cli::boot::BootMachine;
use i8080_cli::{disk, mkdisk};
use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};
use std::path::{Path, PathBuf};

/// PROBE21.COM — STA 33h to 0283h, MOV A,M print it, CR; STA AAh to 0282h,
/// LHLD 0282h print L and H, CR, exit.
const PROBE21: &[u8] = &[
    0x3E, 0x33, 0x32, 0x83, 0x02, 0x21, 0x83, 0x02, 0x7E, 0x5F, 0x0E, 0x02, 0xCD, 0x05, 0x00, 0x1E,
    0x0D, 0x0E, 0x02, 0xCD, 0x05, 0x00, 0x3E, 0xAA, 0x32, 0x82, 0x02, 0x2A, 0x82, 0x02, 0x5D, 0x0E,
    0x02, 0xCD, 0x05, 0x00, 0x5C, 0x0E, 0x02, 0xCD, 0x05, 0x00, 0x1E, 0x0D, 0x0E, 0x02, 0xCD, 0x05,
    0x00, 0xC3, 0x00, 0x00,
];

/// PROBE22.COM — B=4, print 'X', print B, CR, exit. Tests whether the BDOS
/// console-output call preserves B across the call.
const PROBE22: &[u8] = &[
    0x06, 0x04, 0x1E, 0x58, 0x0E, 0x02, 0xCD, 0x05, 0x00, 0x78, 0x5F, 0x0E, 0x02, 0xCD, 0x05, 0x00,
    0x1E, 0x0D, 0x0E, 0x02, 0xCD, 0x05, 0x00, 0xC3, 0x00, 0x00,
];

/// PROBE24.COM — a BDOS-call loop with the counter in memory (0200h), so no
/// register has to survive the BDOS call (the BDOS returns its value in BA
/// and restores SP, clobbering A/B/HL). Must print 04 03 02 01 then CR.
const PROBE24: &[u8] = &[
    0x3E, 0x04, 0x32, 0x00, 0x02, 0x3A, 0x00, 0x02, 0x5F, 0x0E, 0x02, 0xCD, 0x05, 0x00, 0x3A, 0x00,
    0x02, 0x3D, 0x32, 0x00, 0x02, 0xC2, 0x05, 0x01, 0x1E, 0x0D, 0x0E, 0x02, 0xCD, 0x05, 0x00, 0xC3,
    0x00, 0x00,
];

/// PROBE25.COM — LHLD 0006h (the BDOS base word at page zero), CONOUT L and
/// H, CR, warm boot. The guest's own view of word@6 must equal the host's
/// bus.read(6)/(7) — NOTES recorded the guest printing `06 00` on an HD boot
/// where the host had EC (word@6=0006 instead of EC06).
///
/// Encoding care (PROBE22/24's lessons): 5D is MOV E,L and 5C is MOV E,H
/// (5F is MOV E,A), and the BDOS call clobbers HL — so the H print re-runs
/// LHLD 0006h instead of trusting H across the first CONOUT. A probe that
/// prints a clobbered H "sees" 00 where page zero really holds EC; that
/// artifact, not a page-0 divergence, is what NOTES' `06 00` recorded.
const PROBE25: &[u8] = &[
    0x2A, 0x06, 0x00, // LHLD 0006h — L = mem[6]
    0x5D, 0x0E, 0x02, 0xCD, 0x05, 0x00, // MOV E,L; CONOUT L
    0x2A, 0x06, 0x00, // LHLD 0006h again — H = mem[7] (BDOS clobbered it)
    0x5C, 0x0E, 0x02, 0xCD, 0x05, 0x00, // MOV E,H; CONOUT H
    0x1E, 0x0D, 0x0E, 0x02, 0xCD, 0x05, 0x00, // CR
    0xC3, 0x00, 0x00, // JMP 0000h — warm boot back to the CCP
];

fn scratch() -> PathBuf {
    let base = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
    let d = Path::new(&base).join("opencode").join("m5-bootmem");
    std::fs::create_dir_all(&d).expect("scratch dir");
    d
}

fn write_probe(d: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = d.join(name);
    std::fs::write(&p, bytes).expect("write probe");
    p
}

/// Step until `pred` holds for the accumulated output or `cap` steps pass.
/// Returns whether the predicate held.
fn pump(m: &mut BootMachine, got: &mut Vec<u8>, cap: u64, pred: impl Fn(&[u8]) -> bool) -> bool {
    let mut since = 0u32;
    for _ in 0..cap {
        if m.step().is_err() {
            break;
        }
        since += 1;
        if since >= 200 {
            got.extend(m.bus.take_output());
            since = 0;
            if pred(got) {
                return true;
            }
        }
    }
    got.extend(m.bus.take_output());
    pred(got)
}

fn prompts(out: &[u8]) -> usize {
    out.windows(2).filter(|w| *w == b"A>").count()
}

#[test]
fn m5_boot_memory_is_intact_and_bdos_call_loops_survive() {
    let d = scratch();
    let img = d.join("hd.img");
    if img.exists() {
        std::fs::remove_file(&img).expect("remove old image");
    }
    mkdisk::mkdisk_hd_file(&img, false).expect("mkdisk hd");
    let p22 = write_probe(&d, "PROBE22.COM", PROBE22);
    let p21 = write_probe(&d, "PROBE21.COM", PROBE21);
    let p24 = write_probe(&d, "PROBE24.COM", PROBE24);
    let p25 = write_probe(&d, "PROBE25.COM", PROBE25);
    disk::put_files(&img, &[&p22, &p21, &p24, &p25]).expect("put probes");

    let mut m = BootMachine::new_with_kind(&img, None, CpuKind::Z80).expect("boot machine");

    // --- host-side truth right after cold_boot, before a single step ---
    let sys = mkdisk::hd_system_bytes();
    let mut sys_diff = None;
    for (i, b) in sys.iter().enumerate() {
        let actual = m.bus.read((0xE400 + i) as u16);
        if actual != *b {
            sys_diff = Some((0xE400 + i, *b, actual));
            break;
        }
    }
    println!("cold-boot sys_diff={:?}", sys_diff);
    assert_eq!(
        sys_diff, None,
        "system image diverges from hd_system_bytes at {:?} (expected, actual)",
        sys_diff
    );

    let mut got: Vec<u8> = Vec::new();
    assert!(
        pump(&mut m, &mut got, 5_000_000, |o| prompts(o) >= 1),
        "no A> prompt: {:?}",
        String::from_utf8_lossy(&got)
    );

    // --- host-side truth after the cold boot reached the prompt ---
    let mut page0 = [0u8; 16];
    for (i, b) in page0.iter_mut().enumerate() {
        *b = m.bus.read(i as u16);
    }
    let word6 = u16::from_le_bytes([m.bus.read(6), m.bus.read(7)]);
    println!("page0: {:02X?} word@6={:04X}", page0, word6);

    // gocpm left the warm-boot vector at 0, the BDOS JMP at 5, and the BDOS
    // base (EC06h) in word@6 — the compiler runtime reads word@6 to bound
    // its BSS, so a zero there is the "Not enough memory to run."
    assert_eq!(
        &page0[0..3],
        &[0xC3, 0x03, 0xFA],
        "page-zero warm-boot vector wrong: {:02X?}",
        &page0[0..3]
    );
    assert_eq!(
        &page0[5..8],
        &[0xC3, 0x06, 0xEC],
        "page-zero BDOS vector wrong: {:02X?}",
        &page0[5..8]
    );
    assert_eq!(word6, 0xEC06, "word@6 is {:04X}, expected EC06", word6);

    // --- PROBE22: does the BDOS console call preserve B? ---
    m.bus.push_input(b"PROBE22\r");
    let before = prompts(&got);
    assert!(
        pump(&mut m, &mut got, 2_000_000, |o| prompts(o) > before),
        "PROBE22 never returned to A>"
    );
    let tail = &got[got.len().saturating_sub(12)..];
    println!("PROBE22 tail: {:02X?}", tail);
    // The BDOS returns its value in BA (retmon: `lhld aret! mov a,l! mov
    // b,h`), so B is clobbered to the (zero) return value on every call —
    // real CP/M callers save B across BDOS calls. Confirm the convention.
    assert!(
        tail.windows(3).any(|w| *w == [0x58, 0x00, 0x0D]),
        "expected 'X' 00 CR (B clobbered by the BDOS return): {:02X?}",
        tail
    );

    // --- PROBE21 (known-good STA/LHLD probe) through the real CCP ---
    m.bus.push_input(b"PROBE21\r");
    let before = prompts(&got);
    assert!(
        pump(&mut m, &mut got, 2_000_000, |o| prompts(o) > before),
        "PROBE21 never returned to A>"
    );
    let dma = [m.bus.read(0x282), m.bus.read(0x283)];
    println!(
        "PROBE21 tail: {:02X?} dma@282={:02X?}",
        &got[got.len().saturating_sub(24)..],
        dma
    );
    assert_eq!(&dma, &[0xAA, 0x33], "PROBE21's DMA bytes at 0282h");

    // --- PROBE24: a BDOS-call loop with the counter in memory ---
    let pre24 = got.len();
    m.bus.push_input(b"PROBE24\r");
    let before = prompts(&got);
    let returned = pump(&mut m, &mut got, 2_000_000, |o| prompts(o) > before);
    let head = &got[pre24..(pre24 + 24).min(got.len())];
    let tail = &got[got.len().saturating_sub(16)..];
    println!(
        "PROBE24 returned={} head: {:02X?} tail: {:02X?}",
        returned, head, tail
    );
    assert!(
        returned,
        "PROBE24 never returned to A> (memory-counter BDOS-call loop)"
    );
    assert!(
        tail.windows(5)
            .any(|w| *w == [0x04, 0x03, 0x02, 0x01, 0x0D]),
        "countdown bytes missing: {:02X?}",
        tail
    );

    // --- word@6 after a transient has run: does the guest's page-zero view
    // still match the host's? (probe25 saw H=00 where the host has EC.) ---
    let word6b = u16::from_le_bytes([m.bus.read(6), m.bus.read(7)]);
    let vec5 = [m.bus.read(5), m.bus.read(6), m.bus.read(7)];
    println!("after-probe word@6={:04X} vec@5={:02X?}", word6b, vec5);
    assert_eq!(word6b, 0xEC06, "word@6 changed after a transient ran");

    // --- PROBE25: the guest's own LHLD 6 + CONOUT must see the same word@6
    // the host reads (EC06). NOTES recorded the guest printing `06 00` on an
    // HD boot — the page-0 divergence this item fixes. ---
    let pre25 = got.len();
    m.bus.push_input(b"PROBE25\r");
    let before = prompts(&got);
    assert!(
        pump(&mut m, &mut got, 2_000_000, |o| prompts(o) > before),
        "PROBE25 never returned to A>"
    );
    let out25 = &got[pre25..];
    let post25 = u16::from_le_bytes([m.bus.read(6), m.bus.read(7)]);
    println!(
        "PROBE25 out: {:02X?} host word@6 after: {:04X}",
        &out25[..24.min(out25.len())],
        post25
    );
    assert!(
        out25.windows(3).any(|w| *w == [0x06, 0xEC, 0x0D]),
        "guest word@6 is not EC06 (LHLD 6 + CONOUT printed something else): {:02X?}",
        out25
    );
}

/// Diagnostic split: PROBE25's bytes written straight into 0100h (no CCP, no
/// file path) on a fresh HD machine — separates "the machine's page-0 view"
/// from "the CCP/file-load path".
#[test]
fn probe25_direct_on_a_fresh_machine() {
    let d = scratch();
    let img = d.join("direct.img");
    if img.exists() {
        std::fs::remove_file(&img).expect("remove old image");
    }
    mkdisk::mkdisk_hd_file(&img, false).expect("mkdisk hd");
    let mut m = BootMachine::new_with_kind(&img, None, CpuKind::Z80).expect("boot machine");
    let mut got: Vec<u8> = Vec::new();
    assert!(
        pump(&mut m, &mut got, 5_000_000, |o| prompts(o) >= 1),
        "no A> prompt: {:?}",
        String::from_utf8_lossy(&got)
    );
    let pre = u16::from_le_bytes([m.bus.read(6), m.bus.read(7)]);
    for (i, b) in PROBE25.iter().enumerate() {
        m.bus.write(0x100 + i as u16, *b);
    }
    m.cpu.set_pc(0x100);
    let _ = m.step(); // LHLD 0006h
    println!(
        "direct: host word@6 before={:04X} cpu h l = {:02X} {:02X}",
        pre,
        m.cpu.h(),
        m.cpu.l()
    );
    let mut got2: Vec<u8> = Vec::new();
    let back = pump(&mut m, &mut got2, 500_000, |o| prompts(o) >= 1);
    println!(
        "direct: returned={back} out={:02X?}",
        &got2[..24.min(got2.len())]
    );
    assert!(
        got2.windows(3).any(|w| *w == [0x06, 0xEC, 0x0D]),
        "direct PROBE25 did not see EC06: {:02X?}",
        got2
    );
}

/// Run `setup` + `body` at 0100h on a CpmBus (LXI SP,0FF00h first, JMP 0000h
/// at the end — the z80_ixiy harness pattern), returning the final state.
fn run_index_case(setup: &[u8], body: &[u8]) -> (Cpu, CpmBus) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.extend_from_slice(body);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h: halt
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached the halt");
    (cpu, bus)
}

/// EX (SP),IX / EX (SP),IY ground truth: the index swaps with the word at
/// (SP); SP does not move; no flags are touched.
///
/// This is the instruction the HI-TECH C driver's call trampoline (6000h:
/// `FD E3` ... `FD E9`) is built on — with E3 decoded as PUSH ix, IY keeps
/// the string-scan leftover (7096h, past the image) and `JP (IY)` lands in
/// the heap, which is the crash chain behind "Not enough memory to run.".
/// Red while E3 falls into the PUSH branch; green once it swaps.
#[test]
fn ex_sp_index_swaps_with_sp_untouched() {
    // Preset the index to 1234h and put A5A5h on the stack at (SP)=0FF00h
    // (LXI H,nn / MVI A,n / MOV M,A / INC H — no flag effects).
    let preset = |prefix: u8| -> Vec<u8> {
        let mut s = vec![prefix, 0x21, 0x34, 0x12]; // LD ix/iy,1234h
        s.extend_from_slice(&[0x21, 0x00, 0xFF]); // LXI H,0FF00h
        s.extend_from_slice(&[0x3E, 0xA5, 0x77]); // MVI A,0A5h; MOV M,A
        s.push(0x23); // INC H
        s.extend_from_slice(&[0x3E, 0xA5, 0x77]); // MVI A,0A5h; MOV M,A
        s
    };
    for (prefix, name) in [(0xDDu8, "IX"), (0xFD, "IY")] {
        let body = [prefix, 0xE3]; // EX (SP),ix/iy
        let (cpu, mut bus) = run_index_case(&preset(prefix), &body);
        let sp = cpu.sp();
        let got_sp_word = u16::from_le_bytes([bus.read(sp), bus.read(sp.wrapping_add(1))]);
        let idx = if prefix == 0xDD {
            cpu.get_state().ix
        } else {
            cpu.get_state().iy
        };
        println!("{name}: sp={sp:04X} idx={idx:04X} (sp)={got_sp_word:04X}");
        assert_eq!(sp, 0xFF00, "EX (SP),{name} moved SP");
        assert_eq!(idx, 0xA5A5, "EX (SP),{name} did not load the stack word");
        assert_eq!(
            got_sp_word, 0x1234,
            "EX (SP),{name} did not store the index"
        );
    }
}
