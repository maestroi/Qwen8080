//! M5a-4 — the DD/FD register-direct group takes NO displacement byte.
//!
//! The HI-TECH Z80 C compiler's sign-extend idiom is `FD 6F 17 9F 67`
//! (LD IYL,A / RLA / SBB A,A / LD H,A — IYL is the scratch half of IY).
//! `FD 6F` has rm=7 (register-direct: the sub-opcode IS the whole
//! instruction, two bytes, no displacement) — only rm=6 ((IY+d)) and the
//! reg=6 store forms carry a displacement byte. The core used to read a
//! displacement unconditionally for every sub in 0x40..=0x7F, so a
//! register-direct form swallowed the NEXT instruction's first byte and
//! the stream desynced — the compile chain ran into the heap. Red on that
//! bug; green once register-direct forms consume exactly two bytes.
//!
//! Ground truth: the documented Z80 index group (CPCWiki's Z80 page, read
//! as data) — the register-direct LD forms are the reg≠6 AND rm≠6 cells
//! of the mod=01 table: LD r,A (rm=7), LD r,IXH/IXL (rm=4/5), LD
//! IXH/IXL,r (reg=4/5), all two-byte no-displacement. Cross-checked
//! against the SST golden case "FD 6F 0000": IY 413E→41F7 (low byte = A),
//! PC +2 — the prefix is ACTIVE (destination is IYL, not L).

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// Run `setup` + `body` at 0100h on a CpmBus; the program ends in
/// JMP 0000h (run_cpm's halt trap). Returns (cpu, bus).
fn run_cpu(setup: &[u8], body: &[u8]) -> (Cpu, CpmBus) {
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

/// `LD IXL,A` under the DD prefix (DD 6F): rm=7 register-direct, two
/// bytes, no displacement. IX=1234h so IX must become 125Ah; the marker
/// after it (MVI B,11h) must execute intact.
#[test]
fn dd_reg_direct_ld_ixl_a_takes_no_displacement() {
    let setup = vec![0xDD, 0x21, 0x34, 0x12, 0x3E, 0x5A]; // LD IX,1234h; MVI A,5Ah
    let body = vec![0xDD, 0x6F, 0x06, 0x11]; // DD 6F (LD IXL,A); MVI B,11h
    let (cpu, _bus) = run_cpu(&setup, &body);
    let st = cpu.get_state();
    assert_eq!(st.ix, 0x125A, "DD 6F: IXL = A");
    assert_eq!(cpu.b(), 0x11, "the marker after DD 6F ran intact");
}

/// `LD IYL,A` under the FD prefix (FD 6F) — the HI-TECH sign-extend idiom.
/// IY=3456h so IY must become 34A5h; the marker after it (MVI B,22h) must
/// execute intact.
#[test]
fn fd_reg_direct_ld_iyl_a_takes_no_displacement() {
    let setup = vec![0xFD, 0x21, 0x56, 0x34, 0x3E, 0xA5]; // LD IY,3456h; MVI A,A5h
    let body = vec![0xFD, 0x6F, 0x06, 0x22]; // FD 6F (LD IYL,A); MVI B,22h
    let (cpu, _bus) = run_cpu(&setup, &body);
    let st = cpu.get_state();
    assert_eq!(st.iy, 0x34A5, "FD 6F: IYL = A");
    assert_eq!(cpu.b(), 0x22, "the marker after FD 6F ran intact");
}

/// `LD B,IXH` (DD 44): rm=4 register-direct (IXH), two bytes, no
/// displacement. IX=1234h so B becomes 12h; the marker (MVI C,99h) must run.
#[test]
fn dd_reg_direct_ld_b_ixh_takes_no_displacement() {
    let setup = vec![0xDD, 0x21, 0x34, 0x12]; // LD IX,1234h
    let body = vec![0xDD, 0x44, 0x0E, 0x99]; // DD 44 (LD B,IXH); MVI C,99h
    let (cpu, _bus) = run_cpu(&setup, &body);
    assert_eq!(cpu.b(), 0x12, "DD 44: B = IXH");
    assert_eq!(cpu.c(), 0x99, "the marker after DD 44 ran intact");
}

/// `LD IXH,B` (DD 60): reg=4 register-direct (IXH dest), two bytes, no
/// displacement. B=7Ch, IX=0000h so IX becomes 7C00h; PUSH IX lands it.
#[test]
fn dd_reg_direct_ld_ixh_b_takes_no_displacement() {
    let setup = vec![0x06, 0x7C, 0xDD, 0x21, 0x00, 0x00]; // MVI B,7Ch; LD IX,0
    let body = vec![0xDD, 0x60, 0xDD, 0xE5]; // DD 60 (LD IXH,B); PUSH IX
    let (_cpu, mut bus) = run_cpu(&setup, &body);
    // SP was 0FF00h; PUSH IX stored lo at 0FEFEh, hi at 0FEFFh. IX=7C00h.
    assert_eq!(bus.read(0xFEFE), 0x00, "DD 60: IX low kept");
    assert_eq!(bus.read(0xFEFF), 0x7C, "DD 60: IXH = B");
}
