//! M7 — Z80 flag semantics and the undocumented duplicates.
//!
//! Ground truth: CPCWiki's Z80 instruction table (Wayback snapshot of
//! cpcwiki.eu/index.php/Z80 — read as data, never copied): its flag
//! columns say N = bit 1 is set by subtraction (SUB/SBC/CP/CPI/CPD/NEG)
//! and cleared by ADD/ADC/logic, that INC sets N = 0 and DEC N = 1, that
//! the CB shifts/rotates and BIT set N = 0, that CPL sets N = 1 and H = 1,
//! that SCF/CCF clear N (SCF also H = 0; CCF: H := old C), that P/V is
//! overflow after arithmetic (ADD/ADC/SUB/SBC/CP/NEG/INC/DEC) and parity
//! after logic (AND/OR/XOR/RLD/RRD/CB shifts/DAA), and that the
//! undocumented bits 5 and 3 are bits 5 and 3 of the result byte (CP takes
//! them from the operand, per its Effect column). DAA's Effect column is
//! the CPCWiki formula: with N, subtract 6 if H or (A & 0F) > 9 and 0x60
//! if C or A > 0x99; without N, add instead; then C := C OR (A > 0x99),
//! H := A.4 XOR tmp.4, S/Z/P-V/F5/F3 from tmp, N untouched. The 8080 mode
//! keeps its own documented behaviour (parity after INR/DCR, the bit-3
//! model of AND's AC, bit 1 hardwired 1, bits 3/5 zero, the 8080 DAA) —
//! these tests pin both halves. ZEXDOC's masks (0D7h keeps N, excludes
//! bits 3/5) are the M8 arbiter.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

const DATA: u16 = 0x2000;
/// The flags byte after `PUSH PSW` alone (SP = 0FF00h).
const F1: u16 = 0xFEFE;

fn run_cpu_kind(kind: CpuKind, setup: &[u8], body: &[u8], obs: &[u8]) -> (Cpu, CpmBus) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.extend_from_slice(body);
    code.extend_from_slice(obs);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h: halt
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(kind);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached the halt");
    (cpu, bus)
}

fn run_cpu(setup: &[u8], body: &[u8], obs: &[u8]) -> (Cpu, CpmBus) {
    run_cpu_kind(CpuKind::Z80, setup, body, obs)
}

fn mvi(r: u8, v: u8) -> Vec<u8> {
    vec![0x06 + r * 8, v]
}
fn lxi(rp: u8, v: u16) -> Vec<u8> {
    vec![0x01 + (rp << 4), v as u8, (v >> 8) as u8]
}
fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = lxi(2, a);
    s.extend_from_slice(&mvi(7, v));
    s.push(0x77);
    s
}
fn push_psw() -> Vec<u8> {
    vec![0xF5]
}

/// Z80 mode: N (bit 1) after arithmetic and logic — full flag bytes,
/// S Z F5 H F3 P/V N C.
#[test]
fn n_flag_subtraction_sets_bit1() {
    // SUB: 5-3 = 2, no borrow (H=0), N=1, no overflow.
    let (cpu, mut bus) = run_cpu(&[], &[0x3E, 0x05, 0xD6, 0x03], &push_psw());
    assert_eq!(cpu.a(), 2);
    assert_eq!(bus.read(F1), 0x02, "SUB 5-3 flags");
    // SBC: 5-3-1 = 1 after SCF, no borrow, N=1.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x05, 0x37, 0xDE, 0x03], &push_psw());
    assert_eq!(bus.read(F1), 0x02, "SBC 5-3-1 flags");
    // CP: 5-0A = FB: borrow (C=1), H=1 (5 < 0A bit-3), N=1, no overflow
    // (both operands positive); F3 comes from the OPERAND 0A (bit 3),
    // not the result FB.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x05, 0xFE, 0x0A], &push_psw());
    assert_eq!(bus.read(F1), 0x9B, "CP 5 vs 0A flags");
    // NEG: 0-1 = FF: H=1, C=1, N=1, P/V=0 (only 80h overflows).
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x01, 0xED, 0x44], &push_psw());
    assert_eq!(bus.read(F1), 0xBB, "NEG 1 flags");
    // CPI: A=5 vs (HL)=5, BC=2 -> P/V=1, Z=1, H=0 (no borrow on the
    // match), C=0, N=1.
    let setup = [poke(DATA, 5), lxi(0, 2)].concat();
    let (_, mut bus) = run_cpu(&setup, &[0xED, 0xA1], &push_psw());
    assert_eq!(bus.read(F1), 0x46, "CPI flags");
    // ADD/ADC/logic clear N: 5+3 = 8 (F3=1 from the result's bit 3).
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x05, 0xC6, 0x03], &push_psw());
    assert_eq!(bus.read(F1), 0x08, "ADD flags, N=0");
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x05, 0x37, 0xCE, 0x03], &push_psw());
    assert_eq!(bus.read(F1), 0x08, "ADC flags, N=0 (F3 from result 9)");
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x0F, 0xEE, 0x0F], &push_psw());
    assert_eq!(bus.read(F1), 0x44, "XOR flags, N=0");
    // ADD HL,HL: S/Z untouched (stay 0), H = bit-11 carry = 0, C = 1, N=0.
    let (_, mut bus) = run_cpu(&[], &[0x21, 0x00, 0x80, 0xED, 0x29], &push_psw());
    assert_eq!(bus.read(F1), 0x01, "ADD HL flags, N=0");
}

/// Z80 mode: P/V is signed overflow after arithmetic — cases where the
/// parity reading of the same result differs.
#[test]
fn pv_overflow_after_arithmetic() {
    // 7F+1 = 80: overflow (P/V=1), parity would say 0. H=1 (nibble carry).
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x7F, 0xC6, 0x01], &push_psw());
    assert_eq!(bus.read(F1), 0x94, "ADD 7F+1 overflow");
    // 80-1 = 7F: overflow (signs differ, result sign flips), H=1 (bit-3
    // borrow 0 < 1), N=1.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x80, 0xD6, 0x01], &push_psw());
    assert_eq!(bus.read(F1), 0x3E, "SUB 80-1 overflow");
    // INC 7F -> 80: P/V=1, N=0, H=1; DEC 80 -> 7F: P/V=1, N=1, H=1 (borrow).
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x7F, 0x3C], &push_psw());
    assert_eq!(bus.read(F1), 0x94, "INC 7F overflow");
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x80, 0x3D], &push_psw());
    assert_eq!(bus.read(F1), 0x3E, "DEC 80 overflow");
    // No overflow: 1+2 = 3, P/V=0.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x01, 0xC6, 0x02], &push_psw());
    assert_eq!(bus.read(F1), 0x00, "ADD 1+2 no overflow");
}

/// Z80 mode: P/V is parity after logic — cases where an overflow reading
/// would differ. AND's H is 1 in Z80 mode even with bit 3 clear in both
/// operands (the 8080's bit-3 model stays in 8080 mode, below).
#[test]
fn pv_parity_after_logic() {
    // 5 AND 3 = 1: parity of 1 is odd -> P/V=0; H=1 (Z80 AND).
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x05, 0xE6, 0x03], &push_psw());
    assert_eq!(bus.read(F1), 0x10, "AND 5&3 parity");
    // 3 AND 3 = 3: parity even -> P/V=1.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x03, 0xE6, 0x03], &push_psw());
    assert_eq!(bus.read(F1), 0x14, "AND 3&3 parity");
    // 30 OR 0C = 3C: parity even -> P/V=1, F3/F5 from the result.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x30, 0xF6, 0x0C], &push_psw());
    assert_eq!(bus.read(F1), 0x2C, "OR 30|0C parity");
    // The fixture hardware swaps RLD/RRD: ED 67 is the RRD op — A=00,
    // (HL)=09 -> A=09: Z=0, P/V=parity(09)=1, H=0, N=0, F3=1.
    let (cpu, mut bus) = run_cpu(&poke(DATA, 0x09), &[0x3E, 0x00, 0xED, 0x67], &push_psw());
    assert_eq!(cpu.a(), 0x09, "ED 67 is the RRD op on this machine");
    assert_eq!(bus.read(F1), 0x0C, "RRD flags, N=0");
}

/// Z80 mode: bits 3 and 5 of the flag byte copy bits 3 and 5 of the
/// result (Young's paper, as the CPCWiki legend).
#[test]
fn f3_f5_copy_result_bits() {
    // 20+09 = 29: bits 3 and 5 set -> F3=F5=1, parity odd -> P/V=0.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x20, 0xC6, 0x09], &push_psw());
    assert_eq!(bus.read(F1), 0x28, "result 29: F3=F5=1");
    // 08+00 = 08: only bit 3.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x08, 0xC6, 0x00], &push_psw());
    assert_eq!(bus.read(F1), 0x08, "result 08: F3=1, F5=0");
    // 20+00 = 20: only bit 5.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x20, 0xC6, 0x00], &push_psw());
    assert_eq!(bus.read(F1), 0x20, "result 20: F3=0, F5=1");
    // SUB 29-00 = 29: N=1, no bit-3 borrow -> H=0, F3=F5=1 from the result.
    let (_, mut bus) = run_cpu(&[], &[0x3E, 0x29, 0xD6, 0x00], &push_psw());
    assert_eq!(bus.read(F1), 0x2A, "SUB result 29: F3=F5=1, N=1, H=0");
}

/// Z80 DAA follows N (the CPCWiki Effect column); the 8080 DAA does not.
#[test]
fn daa_uses_n() {
    // N=0, A=10, H=1: add 6 -> 16, no upper correction (10 !> 99),
    // H := A.4 XOR tmp.4 = 1 XOR 1 = 0, P/V = parity(16) = 0.
    let (cpu, mut bus) = run_cpu(&[], &[0x3E, 0x0A, 0xC6, 0x06, 0x27], &push_psw());
    assert_eq!(cpu.a(), 0x16, "DAA after add: 10+6");
    assert_eq!(bus.read(F1), 0x00, "DAA after add flags");
    // N=1, A=16 (SUB 6 from 16: 6-6 borrows nothing, H=0): no correction —
    // low nibble 0, A <= 99 — A stays 16, H := A.4 XOR tmp.4 = 1 XOR 1 = 0,
    // P/V = parity(16) = 0, N stays 1.
    let (cpu, mut bus) = run_cpu(&[], &[0x3E, 0x16, 0xD6, 0x06, 0x27], &push_psw());
    assert_eq!(cpu.a(), 0x10, "DAA after sub: 16-6, no correction");
    assert_eq!(bus.read(F1), 0x02, "DAA after sub flags");
    // N=0, A=9A, C=0: nibble A>9 -> +6 -> A0; A>99 -> +60 -> 00 (wrap),
    // C := 1, H := A.4(1) XOR 0 = 1, Z=1, P/V = parity(0) = 1.
    let (cpu, mut bus) = run_cpu(&[], &[0x3E, 0x9A, 0x27], &push_psw());
    assert_eq!(cpu.a(), 0x00, "DAA 9A wraps");
    assert_eq!(bus.read(F1), 0x55, "DAA 9A flags");
    // N=1, A=9A, C=1 (SCF then SUB 66 from 0): nibble A>9 -> -6 -> 94;
    // C=1 -> -60 -> 34; C stays 1, H := A.4(1) XOR tmp.4(1) = 0,
    // P/V = parity(34) = 0 (3 bits, odd), F5=1 (34's bit 5), N stays 1.
    let (cpu, mut bus) = run_cpu(&[], &[0x3E, 0x00, 0x37, 0xD6, 0x66, 0x27], &push_psw());
    assert_eq!(cpu.a(), 0x34, "DAA sub branch 9A");
    assert_eq!(bus.read(F1), 0x23, "DAA sub branch flags");
}

/// Z80 CPL/SCF/CCF flag effects (the CPCWiki columns).
#[test]
fn cpl_scf_ccf_flags() {
    // CPL: H=1, N=1, F5 from ~A; S/Z/P/C untouched (S stays 0).
    let (cpu, mut bus) = run_cpu(&[], &[0x3E, 0x0F, 0x2F], &push_psw());
    assert_eq!(cpu.a(), 0xF0);
    assert_eq!(bus.read(F1), 0x32, "CPL flags");
    // SCF: C=1, H=0, N=0.
    let (_, mut bus) = run_cpu(&[], &[0x37], &push_psw());
    assert_eq!(bus.read(F1), 0x01, "SCF flags");
    // CCF after SCF: H := old C = 1, C := 0, N=0; again: H=0, C=1.
    let (_, mut bus) = run_cpu(&[], &[0x37, 0x3F], &push_psw());
    assert_eq!(bus.read(F1), 0x10, "CCF flags");
    let (_, mut bus) = run_cpu(&[], &[0x37, 0x3F, 0x3F], &push_psw());
    assert_eq!(bus.read(F1), 0x01, "CCF twice flags");
}

/// The 8080 mode changes nothing: parity after INR/DCR, the bit-3 model
/// of AND's AC, bit 1 hardwired 1, bits 3/5 zero, the 8080 DAA, CPL/SCF/
/// CMC without the Z80 extras.
#[test]
fn i8080_mode_unchanged() {
    // INR 7F -> 80: 8080 parity (odd -> P/V=0), AC=1, bit 1 = 1.
    let (_, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x7F, 0x3C], &push_psw());
    assert_eq!(bus.read(F1), 0x92, "8080 INR parity");
    // DCR 80 -> 7F: parity odd -> 0, AC = no borrow = 0, bit 1 = 1.
    let (_, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x80, 0x3D], &push_psw());
    assert_eq!(bus.read(F1), 0x02, "8080 DCR");
    // AND 5&3: the 8080's bit-3 model -> AC=0, bit 1 = 1.
    let (_, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x05, 0xE6, 0x03], &push_psw());
    assert_eq!(bus.read(F1), 0x02, "8080 AND AC bit-3");
    // ADD 7F+1: parity, bit 1 = 1 (no overflow P/V): S|H|bit1 = 0x92.
    let (_, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x7F, 0xC6, 0x01], &push_psw());
    assert_eq!(bus.read(F1), 0x92, "8080 ADD parity");
    // DAA 9A: the 8080 algorithm (the +6 carries out of bit 3: AC=1),
    // bit 1 = 1: Z|H|P|bit1|C = 0x57.
    let (cpu, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x9A, 0x27], &push_psw());
    assert_eq!(cpu.a(), 0x00);
    assert_eq!(bus.read(F1), 0x57, "8080 DAA");
    // CPL/SCF/CMC: no flag effects beyond the 8080's own.
    let (_, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x0F, 0x2F], &push_psw());
    assert_eq!(bus.read(F1), 0x02, "8080 CPL no flags");
    let (_, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x37], &push_psw());
    assert_eq!(bus.read(F1), 0x03, "8080 SCF");
    let (_, mut bus) = run_cpu_kind(CpuKind::I8080, &[], &[0x37, 0x3F], &push_psw());
    assert_eq!(bus.read(F1), 0x02, "8080 CMC");
}

/// The 8080-duplicate opcodes execute as Z80 instructions (regression —
/// M3–M6 landed them; M7 pins them alongside the flag work). Each probe
/// is laid out so the Z80 and the 8080 walk diverge.
#[test]
fn duplicates_execute_as_z80() {
    // 08 EX AF,AF': A 11 -> 00 (A2 = 00).
    let (cpu, _) = run_cpu(&[], &[0x3E, 0x11, 0x08], &[]);
    assert_eq!(cpu.a(), 0x00, "EX AF,AF' swapped A");
    // 10 DJNZ: loops twice (B 2->1->0), then MVI A,77.
    let (cpu, _) = run_cpu(&[], &[0x06, 0x02, 0x10, 0xFE, 0x3E, 0x77], &[]);
    assert_eq!((cpu.b(), cpu.a()), (0, 0x77), "DJNZ looped twice");
    // 18 JR +2 taken -> A stays 11 (skips MVI A,22).
    let (cpu, _) = run_cpu(&[], &[0x3E, 0x11, 0x18, 0x02, 0x3E, 0x22], &[]);
    assert_eq!(cpu.a(), 0x11, "JR taken");
    // 20 JR NZ with Z=1 (ANI 00): not taken -> A=22; taken would give 11.
    let (cpu, _) = run_cpu(
        &[],
        &[0x3E, 0x11, 0x3E, 0x00, 0xE6, 0x00, 0x20, 0x02, 0x3E, 0x22],
        &[],
    );
    assert_eq!(cpu.a(), 0x22, "JR NZ not taken on Z");
    // 28 JR Z with Z=0 (ANI 01): not taken -> A=22.
    let (cpu, _) = run_cpu(
        &[],
        &[0x3E, 0x11, 0x3E, 0x01, 0xE6, 0x01, 0x28, 0x02, 0x3E, 0x22],
        &[],
    );
    assert_eq!(cpu.a(), 0x22, "JR Z not taken on NZ");
    // 38 JR C with C=1 (SCF): taken -> A stays 11.
    let (cpu, _) = run_cpu(&[], &[0x3E, 0x11, 0x37, 0x38, 0x02, 0x3E, 0x22], &[]);
    assert_eq!(cpu.a(), 0x11, "JR C taken");
    // 30 JR NC with C=0: taken -> A stays 11.
    let (cpu, _) = run_cpu(&[], &[0x3E, 0x11, 0x30, 0x02, 0x3E, 0x22], &[]);
    assert_eq!(cpu.a(), 0x11, "JR NC taken");
    // CB 00 RLC B: 41 -> 82.
    let (cpu, _) = run_cpu(&[], &[0x06, 0x41, 0xCB, 0x00], &[]);
    assert_eq!(cpu.b(), 0x82, "CB RLC B");
    // ED 44 NEG: A 1 -> FF.
    let (cpu, _) = run_cpu(&[], &[0x3E, 0x01, 0xED, 0x44], &[]);
    assert_eq!(cpu.a(), 0xFF, "ED NEG");
    // DD: LD IX,1234 / INC IX / PUSH IX -> stack FEFE=35, FEFF=12.
    let (_, mut bus) = run_cpu(&[], &[0xDD, 0x21, 0x34, 0x12, 0xDD, 0x23, 0xDD, 0xE5], &[]);
    assert_eq!(
        (bus.read(F1), bus.read(0xFEFF)),
        (0x35, 0x12),
        "DD IX group"
    );
    // FD: same with IY.
    let (_, mut bus) = run_cpu(&[], &[0xFD, 0x21, 0x34, 0x12, 0xFD, 0x23, 0xFD, 0xE5], &[]);
    assert_eq!(
        (bus.read(F1), bus.read(0xFEFF)),
        (0x35, 0x12),
        "FD IY group"
    );
}

/// In 8080 mode the duplicate opcodes keep the 8080's behaviour: 08 is a
/// no-op (A stays 11), 10/18 no-op (the walk differs), CB leaves B, ED
/// leaves A (44 = LD B,H).
#[test]
fn duplicates_8080_unchanged() {
    let (cpu, _) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x11, 0x08], &[]);
    assert_eq!(cpu.a(), 0x11, "8080: 08 no-op");
    let (cpu, _) = run_cpu_kind(
        CpuKind::I8080,
        &[],
        &[0x06, 0x02, 0x10, 0xFE, 0x3E, 0x77],
        &[],
    );
    assert_eq!((cpu.b(), cpu.a()), (2, 0x00), "8080: 10 no-op, no loop");
    let (cpu, _) = run_cpu_kind(
        CpuKind::I8080,
        &[],
        &[0x3E, 0x11, 0x18, 0x02, 0x3E, 0x22],
        &[],
    );
    assert_eq!(cpu.a(), 0x22, "8080: 18 no-op, walk hits MVI");
    let (cpu, _) = run_cpu_kind(CpuKind::I8080, &[], &[0x06, 0x41, 0xCB, 0x00], &[]);
    assert_eq!(cpu.b(), 0x41, "8080: CB no-op");
    let (cpu, _) = run_cpu_kind(CpuKind::I8080, &[], &[0x3E, 0x01, 0xED, 0x44], &[]);
    assert_eq!(cpu.a(), 0x01, "8080: ED no-op (44 = LD B,H)");
}
