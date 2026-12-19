//! M3a-2c-r2f — DD/FD CB rm≠6 memory routing: the displacement is consumed
//! and the operand is ALWAYS the memory at (ix+d)/(iy+d), whatever the op
//! byte's rm field (the old register routing wrote B instead — the sst
//! `dd cb` goldens pin memory: mem RMW in 1000/1000 cases of `dd cb __
//! c0/80/00`, and the goldens' `b` field is the known dataset quirk
//! (b = the op's result on memory; real hardware leaves the register —
//! accepted-red there, NOTES). BIT's X/Y come from the effective
//! address's high byte for EVERY rm (sst `dd cb __ 40`: addrhi matches
//! 1000/1000, the operand only 236 — case 0001 below discriminates:
//! mem bit5=1 but the golden's Y=0, addrhi bit5=0).
//!
//! Every case below is SingleStepTests `dd cb` case 0000/0001 verbatim
//! (~/.cache/openloop/sst/z80/dd cb __ {40,c0,80,00}.json): ix, d, the
//! operand byte, the entering F and the expected F are the goldens'.
//! F is preset by POP AF (the core's POP takes the low byte first), the
//! flags read back are the core's own packed byte.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// setup + body at 0100h, ending in JMP 0000h (run_cpm's exit trap).
/// The F/A preset bytes go at 0xFF00/0xFF01 (SP's home) for a POP AF.
fn run(setup: &[u8], f_preset: u8, body: &[u8]) -> (Cpu, CpmBus) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.extend_from_slice(&[0x21, 0x00, 0xFF]); // LXI H,0FF00h
    code.extend_from_slice(&[0x3E, f_preset, 0x77]); // MVI A,f / MOV M,A
    code.extend_from_slice(&[0x23, 0x3E, 0x00, 0x77]); // INX H / MVI A,0 / MOV M,A
    code.extend_from_slice(body);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached the exit");
    (cpu, bus)
}

fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = vec![0x21, a as u8, (a >> 8) as u8]; // LXI H,a
    s.extend_from_slice(&[0x3E, v, 0x77]); // MVI A,v / MOV M,A
    s
}

/// sst "DD CB __ 40 0001": ix=9C71 d=D0 -> addr 9C41, mem=FA, b=94,
/// f_in=60 -> f_out=5C. mem bit5=1 yet the golden's Y=0: X/Y come from
/// addrhi 9C (bit3=1 -> X, bit5=0 -> Y), not the operand. BIT 0 of FA:
/// bit0=0 -> Z=P=1, S reset (b<7), H=1, N=0, C kept (0).
#[test]
fn dd_cb_bit0_rm0_xy_from_addrhi_not_operand() {
    let setup = vec![0xDD, 0x21, 0x71, 0x9C] // LD IX,9C71h
        .into_iter()
        .chain(poke(0x9C41, 0xFA))
        .chain([0x06, 0x94]) // MVI B,94h
        .collect::<Vec<u8>>();
    // POP AF first: F=60h, A=0, SP=FF02h; then the DD CB rm=0 form.
    let (cpu, mut bus) = run(&setup, 0x60, &[0xF1, 0xDD, 0xCB, 0xD0, 0x40]);
    let st = cpu.get_state();
    assert_eq!(st.f, 0x5C, "DD CB D0 40: the golden's full F");
    assert_eq!(st.b, 0x94, "B untouched");
    assert_eq!(bus.read(0x9C41), 0xFA, "BIT never writes");
    assert_eq!(st.ix, 0x9C71, "IX unchanged");
}

/// sst "DD CB __ 40 0000": ix=951F d=0F -> addr 952E, mem=C5, f_in=82
/// -> f_out=10. BIT 0 of C5: bit0=1 -> Z=P=0, S reset (entering S=1),
/// H=1, N=0 (entering N=1), C kept 0, addrhi 95: X=Y=0.
#[test]
fn dd_cb_bit0_rm0_resets_s_and_n() {
    let setup = vec![0xDD, 0x21, 0x1F, 0x95] // LD IX,951Fh
        .into_iter()
        .chain(poke(0x952E, 0xC5))
        .collect::<Vec<u8>>();
    let (cpu, _bus) = run(&setup, 0x82, &[0xF1, 0xDD, 0xCB, 0x0F, 0x40]);
    assert_eq!(cpu.get_state().f, 0x10, "the golden's full F");
}

/// sst "DD CB __ C0 0000": ix=0E8A d=95 (SIGNED: addr 0E1F) — mem
/// 46->47 AND b FA->47 (the result also lands in the op's register:
/// the golden's b_out=47), f_in=a9 stays (SET never touches flags).
#[test]
fn dd_cb_set0_rm0_writes_memory_b_untouched() {
    let setup = vec![0xDD, 0x21, 0x8A, 0x0E] // LD IX,0E8Ah
        .into_iter()
        .chain(poke(0x0E1F, 0x46))
        .chain([0x06, 0xFA]) // MVI B,FAh
        .collect::<Vec<u8>>();
    let (cpu, mut bus) = run(&setup, 0xA9, &[0xF1, 0xDD, 0xCB, 0x95, 0xC0]);
    let st = cpu.get_state();
    assert_eq!(bus.read(0x0E1F), 0x47, "SET 0 writes (ix+d)");
    assert_eq!(st.b, 0x47, "the result also lands in B (op's rm)");
    assert_eq!(st.f, 0xA9, "flags untouched");
}

/// sst "DD CB __ 80 0000" on the FD prefix: iy=EA03 d=3A -> addr EA3D,
/// mem 1B->1A AND b E2->1A (rm!=6 writes the op's register too),
/// f_in=54 stays.
#[test]
fn fd_cb_res0_rm0_writes_memory_b_untouched() {
    let setup = vec![0xFD, 0x21, 0x03, 0xEA] // LD IY,EA03h
        .into_iter()
        .chain(poke(0xEA3D, 0x1B))
        .chain([0x06, 0xE2]) // MVI B,E2h
        .collect::<Vec<u8>>();
    let (cpu, mut bus) = run(&setup, 0x54, &[0xF1, 0xFD, 0xCB, 0x3A, 0x80]);
    let st = cpu.get_state();
    assert_eq!(bus.read(0xEA3D), 0x1A, "RES 0 writes (iy+d)");
    assert_eq!(st.b, 0x1A, "the result also lands in B (op's rm)");
    assert_eq!(st.f, 0x54, "flags untouched");
}

/// sst "DD CB __ 00 0000": ix=0CF9 d=F2 (SIGNED: addr 0CEB) — mem
/// FB->F7 (RLC of the memory byte) AND b FB->F7 (rm!=6 writes the op's
/// register too), f_in=4F -> f_out=A1 (S,PV,C of the result; X/Y from
/// the result: F7 bit5=1 -> Y).
#[test]
fn dd_cb_rlc_rm0_signed_disp_writes_memory() {
    let setup = vec![0xDD, 0x21, 0xF9, 0x0C] // LD IX,0CF9h
        .into_iter()
        .chain(poke(0x0CEB, 0xFB))
        .chain([0x06, 0xFB]) // MVI B,FBh
        .collect::<Vec<u8>>();
    let (cpu, mut bus) = run(&setup, 0x4F, &[0xF1, 0xDD, 0xCB, 0xF2, 0x00]);
    let st = cpu.get_state();
    assert_eq!(bus.read(0x0CEB), 0xF7, "RLC writes (ix-14)");
    assert_eq!(st.f, 0xA1, "the golden's full F");
    assert_eq!(st.b, 0xF7, "the result also lands in B (op's rm)");
}

/// rm=6 keeps the (ix+d) form (z80_ed.rs pins its X/Y-from-addrhi):
/// SET 0,(IX+0) writes memory, not B.
#[test]
fn dd_cb_set0_rm6_still_writes_memory() {
    let setup = vec![0xDD, 0x21, 0x00, 0x20] // LD IX,2000h
        .into_iter()
        .chain(poke(0x2000, 0x00))
        .chain([0x06, 0x00]) // MVI B,00h
        .collect::<Vec<u8>>();
    let (cpu, mut bus) = run(&setup, 0xD5, &[0xF1, 0xDD, 0xCB, 0x00, 0xC6]);
    assert_eq!(bus.read(0x2000), 0x01, "SET 0,(IX+0) writes memory");
    assert_eq!(cpu.get_state().b, 0x00, "B untouched");
}
