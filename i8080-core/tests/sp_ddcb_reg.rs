//! M3a-2c-r2e — DD/FD CB with a register operand: the displacement byte is
//! consumed, but the operand is the REGISTER (rm 0-5,7), not (ix+d). The
//! core's DD CB arm routed every rm to (ix+d), so `DD CB 00 C0` (SET 0,B —
//! the tape's 079 "SET N,(XY),R", whose non-R sibling `DD CB 00 C6`
//! passed) wrote the memory byte instead of B and failed its CRC; hardware
//! sets B. The sst `dd cb` goldens' `b` field is the known golden quirk
//! (b = the op's result on memory) and stays accepted-red; the tape is the
//! authority here.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// Scratch byte the index points at.
const DATA: u16 = 0x2000;
/// S Z H P/V C — bit 1 (N) and the undocumented X/Y (3,5) masked out
/// (z80-cb's F_MASK).
const F_MASK: u8 = 0xD5;

fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = vec![0x21, a as u8, (a >> 8) as u8]; // LXI H,a
    s.extend_from_slice(&[0x3E, v, 0x77]); // MVI A,v / MOV M,A
    s
}

/// setup + body at 0100h, ending in JMP 0000h (run_cpm's halt trap —
/// registers stay readable). Returns (cpu, bus).
fn run(setup: &[u8], body: &[u8]) -> (Cpu, CpmBus) {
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

#[test]
fn dd_cb_set0_b_writes_b_not_memory() {
    // DD CB 00 C0 = SET 0,B: B gets the bit, the (ix+0) byte does not.
    let mut setup = vec![0xDD, 0x21, DATA as u8, (DATA >> 8) as u8]; // LD IX,DATA
    setup.extend_from_slice(&poke(DATA, 0x00));
    setup.extend_from_slice(&[0x06, 0x00]); // MVI B,00h
    let (cpu, mut bus) = run(&setup, &[0xDD, 0xCB, 0x00, 0xC0]);
    let st = cpu.get_state();
    assert_eq!(st.b, 0x01, "SET 0,B sets B's bit 0");
    assert_eq!(bus.read(DATA), 0x00, "the (ix+0) byte is untouched");
    assert_eq!(st.ix, DATA, "IX unchanged");
}

#[test]
fn fd_cb_res0_b_writes_b_not_memory() {
    // FD CB 00 80 = RES 0,B on IY: same routing on the FD prefix.
    let mut setup = vec![0xFD, 0x21, DATA as u8, (DATA >> 8) as u8]; // LD IY,DATA
    setup.extend_from_slice(&poke(DATA, 0xFF));
    setup.extend_from_slice(&[0x06, 0xFF]); // MVI B,0FFh
    let (cpu, mut bus) = run(&setup, &[0xFD, 0xCB, 0x00, 0x80]);
    let st = cpu.get_state();
    assert_eq!(st.b, 0xFE, "RES 0,B clears B's bit 0");
    assert_eq!(bus.read(DATA), 0xFF, "the (iy+0) byte is untouched");
    assert_eq!(st.iy, DATA, "IY unchanged");
}

#[test]
fn dd_cb_bit0_b_tests_the_register() {
    // P3 (H=1 only), B=01h, (IX+0)=00h, BIT 0,B: the flags follow B's
    // bit (Z=0, PV=0), not the memory byte's (which would give Z=1, PV=1).
    let mut setup = vec![0x3E, 0x01, 0xE6, 0x01]; // P3: H=1 only
    setup.extend_from_slice(&[0xDD, 0x21, DATA as u8, (DATA >> 8) as u8]);
    setup.extend_from_slice(&poke(DATA, 0x00));
    setup.extend_from_slice(&[0x06, 0x01]); // MVI B,01h
    let (_cpu, mut bus) = run(&setup, &[0xDD, 0xCB, 0x00, 0x40, 0xF5]);
    assert_eq!(
        bus.read(0xFEFE) & F_MASK,
        0x10,
        "BIT 0,B: Z=0, PV=0, H=1 — the register's bit"
    );
}

#[test]
fn dd_cb_set0_ixd_still_writes_memory() {
    // rm=6 keeps the (ix+d) form: SET 0,(IX+0) writes memory, not B.
    let mut setup = vec![0xDD, 0x21, DATA as u8, (DATA >> 8) as u8]; // LD IX,DATA
    setup.extend_from_slice(&poke(DATA, 0x00));
    setup.extend_from_slice(&[0x06, 0x00]); // MVI B,00h
    let (cpu, mut bus) = run(&setup, &[0xDD, 0xCB, 0x00, 0xC6]);
    assert_eq!(bus.read(DATA), 0x01, "SET 0,(IX+0) writes the memory byte");
    assert_eq!(cpu.get_state().b, 0x00, "B untouched");
}
