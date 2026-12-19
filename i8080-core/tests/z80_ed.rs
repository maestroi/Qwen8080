//! M5 — the ED prefix group executes: the 8-bit group (NEG, RETN, RETI,
//! RLD, RRD, LD I,A / LD A,I, LD R,A / LD A,R, IM 0/1/2), the 16-bit group
//! (ADD/ADC/SBC HL,rr, LD (nn),rr, LD rr,(nn)) and the block/I-O group
//! (LDI/LDDR/LDD/LDIR, CPI/CPIR/CPD/CPDR, INI/INIR/IND/INDR,
//! OUTI/OUTIR/OUTD/OTDR, IN r,(C), IN 0,(C), OUT (C),r, OUT (C),0) with
//! their documented flag effects.
//!
//! Ground truth: CPCWiki's Z80 instruction table (Wayback snapshot of
//! cpcwiki.eu/index.php/Z80 — read as data, never copied): its flag
//! columns and Effect-column formulas — NEG's P/V is overflow ("V");
//! ADD HL,rr leaves S/Z/P alone with H = carry from bit 11 and C = carry
//! out; ADC/SBC HL,rr set S/Z/16-bit-overflow/H/N(0/1)/C; LDI/LDD set
//! H=0, N=0 and P/V = "C" = BC != 0 after the decrement, S/Z/C untouched;
//! CPI/CPD set S/Z/H from A-(HL), N=1, P/V = BC != 0, C untouched;
//! RLD/RRD set S/Z/P from the new A with H=0, N=0, C untouched; LD A,I /
//! LD A,R set S/Z from the byte, H=0, P/V = IFF2, C untouched; IN r,(C)
//! sets S/Z/P from the input byte, H=0, N=0, C untouched; IM, LD I,A,
//! LD R,A, OUT (C),r, OUT (C),0 and the LD (nn),rr / LD rr,(nn) family
//! touch no flags; RETN/RETI pop PC and copy IFF2 to IFF1; DI clears
//! both flip-flops, EI sets both after the next instruction. The block
//! I-O flag formulas (N = tmp.7, S/Z from the decremented B,
//! P/V = parity((tmp2 & 7) ^ B_new), H = C = (tmp2 > 255), tmp2 =
//! tmp + ((C +/- 1) & 0xFF) for INI/IND and tmp + L for OUTI/OUTD with L
//! read after the HL update, per the Effect column's execution order) are
//! that table's; the B-versus-port ordering (INI/IND do the I/O access
//! then decrement B, OUTI/OUTD decrement B then do the I/O access) is the
//! real-hardware logic-analyzer trace in the CPCWiki forum thread "Z80
//! Documentation Errors" (gerald #4, cngsoft #6) — the Bus trait carries
//! only the port's low byte, so only that is observable here. ZEXDOC's
//! masks for these groups are D7h; bit 1 (N) is hardwired 1 in this core
//! until M7 and X/Y (bits 3,5) are M7's, so flag compares mask bit 1 out
//! (F_MASK 0D5h) — N=0 cases (LDI/LDIR, ADD HL, IN r,(C)) compare with
//! the hardwired bit as M4 did. NEG's H keeps M3's rule (H = borrow from
//! the low nibble of 0-A, i.e. set iff A & 0xF != 0): no fetched source
//! pins its value; M8's ZEXDOC is the final arbiter. T-cycle values are
//! placeholders until M6.

use i8080_core::{run_cpm, Bus, CpmBus, Cpu, CpuKind};

/// S Z H P/V C — bit 1 (N) is hardwired 1 until M7; X/Y (bits 3,5) are M7.
const F_MASK: u8 = 0xD5;
/// Source/destination scratch and the nn operand slot.
const DATA: u16 = 0x2000;
const DST: u16 = 0x2100;
const NN: u16 = 0x3000;
/// The flags byte after `PUSH PSW` alone (SP = 0FF00h).
const F1: u16 = 0xFEFE;

/// Run `setup` + the ED bytes + `obs` at 0100h on a CpmBus; the program
/// ends in JMP 0000h (run_cpm's halt trap — unlike CALL 5 it leaves the
/// registers, C included, untouched). Returns (cpu, bus) for direct
/// state/memory checks.
fn run_cpu(setup: &[u8], ed: &[u8], obs: &[u8]) -> (Cpu, CpmBus) {
    let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
    code.extend_from_slice(setup);
    code.extend_from_slice(ed);
    code.extend_from_slice(obs);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h: halt
    let mut bus = CpmBus::default();
    bus.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    run_cpm(&mut cpu, &mut bus);
    assert!(bus.halted, "the case never reached the halt");
    (cpu, bus)
}

/// A CpmBus with a real I/O port: `in_val` is what every port read
/// returns (recorded in `ins`), and every port write is recorded in
/// `outs` as (port, byte).
struct PortBus {
    cpm: CpmBus,
    in_val: u8,
    ins: Vec<u8>,
    outs: Vec<(u8, u8)>,
}

impl Bus for PortBus {
    fn read(&mut self, addr: u16) -> u8 {
        self.cpm.read(addr)
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.cpm.write(addr, v)
    }
    fn in_port(&mut self, port: u8) -> u8 {
        self.ins.push(port);
        self.in_val
    }
    fn out_port(&mut self, port: u8, v: u8) {
        self.outs.push((port, v));
    }
}

/// Run `setup` + the ED bytes + `obs` on a PortBus, ending in JMP 0000h
/// (run_cpm needs a CpmBus, so the I/O cases step directly and stop at the
/// same pc==0000h trap).
fn run_io(setup: &[u8], ed: &[u8], obs: &[u8], in_val: u8) -> (Cpu, PortBus) {
    let mut code = vec![0x31, 0x00, 0xFF];
    code.extend_from_slice(setup);
    code.extend_from_slice(ed);
    code.extend_from_slice(obs);
    code.extend_from_slice(&[0xC3, 0x00, 0x00]); // JMP 0000h: halt
    let mut pb = PortBus {
        cpm: CpmBus::default(),
        in_val,
        ins: Vec::new(),
        outs: Vec::new(),
    };
    pb.cpm.load(&code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_pc(0x0100);
    let mut guard = 0u32;
    while cpu.pc() != 0x0000 && guard < 10_000 {
        cpu.step(&mut pb);
        guard += 1;
    }
    assert_eq!(cpu.pc(), 0x0000, "the I/O case never reached the halt");
    (cpu, pb)
}

fn mvi(r: u8, v: u8) -> Vec<u8> {
    vec![0x06 + r * 8, v]
}
fn lxi(rp: u8, v: u16) -> Vec<u8> {
    vec![0x01 + (rp << 4), v as u8, (v >> 8) as u8]
}
/// Put `v` at address `a` (LXI H,a / MVI A,v / MOV M,A — no flag effect).
fn poke(a: u16, v: u8) -> Vec<u8> {
    let mut s = lxi(2, a);
    s.extend_from_slice(&mvi(7, v));
    s.push(0x77);
    s
}
/// Flag presets — distinctive 8080-documented starting states (as in
/// z80_cb), re-read post-M7: P1 f=51h (Z,H,C set; ADD's P/V is overflow=0,
/// N=0), P2 f=81h (S,C set), P3 f=10h (H set — the Z80 AND always sets H —
/// N=0, rest clear). The preset is only observed by the "flags untouched"
/// full-byte compares below.
fn p1() -> Vec<u8> {
    vec![0x3E, 0xFF, 0xC6, 0x01]
}
fn p2() -> Vec<u8> {
    vec![0x3E, 0xC0, 0xC6, 0xC0]
}
fn p3() -> Vec<u8> {
    vec![0x3E, 0x01, 0xE6, 0x01]
}
fn push_psw() -> Vec<u8> {
    vec![0xF5]
}

/// NEG (ED 44): A <- 0-A; S/Z from the result, P/V = overflow (only
/// A=80h overflows a negation — CPCWiki's "V"), H = M3's rule (the low
/// nibble of A non-zero borrows), C = A non-zero. Every flag is rewritten,
/// so the preset cannot matter.
#[test]
fn neg_rewrites_every_flag() {
    for (a, res, want) in [
        (0x00, 0x00, 0x40), // Z only
        (0x01, 0xFF, 0x91), // S,H,C; PV=0
        (0x80, 0x80, 0x85), // S,PV,C; H=0 (low nibble zero)
        (0x5A, 0xA6, 0x91), // S,H,C
    ] {
        let setup = mvi(7, a); // MVI A,a — no flag effect
        let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0x44], &push_psw());
        assert_eq!(cpu.a(), res, "NEG of {a:02X}: result");
        assert_eq!(
            bus.read(F1) & F_MASK,
            want,
            "NEG of {a:02X}: flags (got {:02X})",
            bus.read(F1)
        );
    }
}

/// NEG' (ED 4C) on real hardware negates the MAIN A — not A' (the manual's
/// claim is not what hardware does; sst's 1000 `ed 4c` cases admit no other
/// rule). Seed A' with a known value, run NEG', `PUSH PSW` for the flags it
/// set, then a second `EX AF,AF'` brings A' back into A: it must still be
/// the untouched seed. Flags mirror `neg_rewrites_every_flag`.
#[test]
fn neg_prime_negates_main_a_not_shadow() {
    for seed in [0x00u8, 0x7A, 0x80] {
        let mut setup = mvi(7, seed); // MVI A,seed — no flag effect
        setup.push(0x08); // EX AF,AF': A' <- seed, A <- old A (0)
        setup.extend_from_slice(&mvi(7, 0x7A)); // A <- 7Ah (A' stays seed)
        let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0x4C], &[0xF5, 0x08]);
        // The flags come from the MAIN A (7Ah -> 86h: S,H,C), not from A'
        // or from a no-op visit; the EX after the PUSH brings the untouched
        // seed back into A.
        assert_eq!(
            bus.read(F1) & F_MASK,
            0x91,
            "NEG' flags from main A=7Ah (got {:02X})",
            bus.read(F1)
        );
        assert_eq!(cpu.a(), seed, "A' untouched (EX brought it back)");
    }
}

/// RLD/RRD: the fixture ZEXDOC's hardware swaps the two data ops — ED 67
/// performs the RRD rotation ((HL) <- (HL>>4) | A&0x0F<<4, A <- A&0xF0 |
/// HL&0x0F) and ED 6F the RLD one ((HL) <- HL&0x0F<<4 | A&0x0F,
/// A <- A&0xF0 | HL>>4); pinned by the fixture ROM's rld group CRC
/// 955ba326. Flags: S/Z/P from the new A, H=0, C untouched.
#[test]
fn rld_rrd_nibbles_and_flags() {
    // ED 67 (RRD op): A=34h, (HL)=12h -> A=32h, (HL)=41h; new A has 3
    // bits (P=0), C kept from P1.
    let mut setup = p1();
    setup.extend_from_slice(&poke(DATA, 0x12));
    setup.extend_from_slice(&mvi(7, 0x34));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0x67], &push_psw());
    assert_eq!(cpu.a(), 0x32, "ED 67 new A");
    assert_eq!(bus.read(DATA), 0x41, "ED 67 new (HL)");
    assert_eq!(bus.read(F1) & F_MASK, 0x01, "ED 67 flags (P=0, C kept)");
    // ED 6F (RLD op): A=34h, (HL)=12h -> A=31h, (HL)=24h; new A has 3
    // bits (P=0).
    let mut setup = p1();
    setup.extend_from_slice(&poke(DATA, 0x12));
    setup.extend_from_slice(&mvi(7, 0x34));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0x6F], &push_psw());
    assert_eq!(cpu.a(), 0x31, "ED 6F new A");
    assert_eq!(bus.read(DATA), 0x24, "ED 6F new (HL)");
    assert_eq!(bus.read(F1) & F_MASK, 0x01, "ED 6F flags (P=0, C kept)");
    // ED 6F edge: A=F0h, (HL)=0Fh -> A=F0h, (HL)=F0h (S=1, P=1: four
    // bits); P3 keeps C=0.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA, 0x0F));
    setup.extend_from_slice(&mvi(7, 0xF0));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0x6F], &push_psw());
    assert_eq!(cpu.a(), 0xF0, "ED 6F edge new A");
    assert_eq!(bus.read(DATA), 0xF0, "ED 6F edge new (HL)");
    assert_eq!(bus.read(F1) & F_MASK, 0x84, "ED 6F edge flags (S,P)");
}

/// LD I,A / LD A,I (ED 47/57) and LD R,A / LD A,R (ED 4F/5F): the store
/// lands in I/R (asserted directly) and the load brings the byte back with
/// S/Z from it, H=0, P/V = IFF2 and C untouched. DI clears IFF2 at once,
/// EI sets both flip-flops after the next instruction (CPCWiki), so the
/// P/V cases below probe IFF2 through all three states.
#[test]
fn ld_i_a_ld_a_i_and_r_roundtrip() {
    // IFF2 = 0 after DI: P/V = 0.
    let mut setup = p1();
    setup.push(0xF3); // DI
    setup.extend_from_slice(&mvi(7, 0x55));
    setup.extend_from_slice(&[0xED, 0x47]); // LD I,A
    setup.extend_from_slice(&mvi(7, 0xAA)); // A changes: a no-op store/load cannot pass
    setup.extend_from_slice(&[0xED, 0x57]); // LD A,I
    let (cpu, mut bus) = run_cpu(&setup, &[], &push_psw());
    assert_eq!(cpu.i(), 0x55, "LD I,A stored");
    assert!(!cpu.iff2(), "DI cleared IFF2");
    assert_eq!(cpu.a(), 0x55, "LD A,I loaded");
    assert_eq!(bus.read(F1) & F_MASK, 0x01, "LD A,I flags, IFF2=0");
    // EI + one instruction: IFF2 = 1 -> P/V = 1.
    let mut setup = p1();
    setup.push(0xFB); // EI
    setup.push(0x00); // NOP: the instruction the enable lands after
    setup.extend_from_slice(&mvi(7, 0x55));
    setup.extend_from_slice(&[0xED, 0x47, 0x3E, 0xAA, 0xED, 0x57]);
    let (_, mut bus) = run_cpu(&setup, &[], &push_psw());
    assert_eq!(bus.read(F1) & F_MASK, 0x05, "LD A,I flags, IFF2=1");
    // EI then DI: IFF2 back to 0.
    let mut setup = p1();
    setup.extend_from_slice(&[0xFB, 0x00, 0xF3]);
    setup.extend_from_slice(&mvi(7, 0x55));
    setup.extend_from_slice(&[0xED, 0x47, 0x3E, 0xAA, 0xED, 0x57]);
    let (_, mut bus) = run_cpu(&setup, &[], &push_psw());
    assert_eq!(bus.read(F1) & F_MASK, 0x01, "LD A,I flags after DI");
    // R round trip with a negative byte: S=1, P/V = IFF2 = 0, H=0, C kept.
    let mut setup = p3();
    setup.extend_from_slice(&mvi(7, 0x80));
    setup.extend_from_slice(&[0xED, 0x4F]); // LD R,A
    setup.extend_from_slice(&mvi(7, 0x11));
    setup.extend_from_slice(&[0xED, 0x5F]); // LD A,R
    let (cpu, mut bus) = run_cpu(&setup, &[], &push_psw());
    // M9 re-pin: R increments on every M1 fetch (UM0080), so after the
    // store the MVI bump and the ED 5F's TWO fetches (prefix + opcode) —
    // A loads 0x83 (the sst corpus rule a=(r+2)&0x7F). `cpu.r()` is read
    // after the program ran on (PUSH PSW + JMP fetches): 0x83 + 2.
    assert_eq!(cpu.r(), 0x85, "LD R,A stored, fetches since");
    assert_eq!(cpu.a(), 0x83, "LD A,R loaded");
    assert_eq!(bus.read(F1) & F_MASK, 0x80, "LD A,R flags (S=1, P=IFF2=0)");
}

/// IM 0/1/2 (ED 46/56/5E): select the interrupt mode, no flag effect (M9
/// consumes the mode; asserted directly here).
#[test]
fn im_modes_select() {
    for (ed, want) in [(0x46u8, 0u8), (0x56, 1), (0x5E, 2)] {
        let (cpu, _) = run_cpu(&p2(), &[0xED, ed], &[]);
        assert_eq!(cpu.im(), want, "IM {ed:02X}");
    }
}

/// RETN (ED 45) / RETI (ED 4D): pop PC and return — the sentinel after the
/// CALL proves the pop. RETI additionally leaves interrupts off when IFF2
/// was 0 (DI): the IFF1 <- IFF2 copy ran and copied a zero.
#[test]
fn retn_reti_return_to_the_caller() {
    for (ret, di) in [(0x45u8, false), (0x4D, true)] {
        let mut code = vec![0x31, 0x00, 0xFF]; // LXI SP,0FF00h
        if di {
            code.push(0xF3); // DI: IFF2 = 0
        }
        code.extend_from_slice(&mvi(7, 0x11)); // a value the sentinel overwrites
        code.extend_from_slice(&[0xCD, 0x00, 0x02]); // CALL 0200h (the RETN slot)
        code.extend_from_slice(&mvi(7, 0x77)); // sentinel at the return address
        code.extend_from_slice(&[0x0E, 0x00, 0xCD, 0x05, 0x00]); // MVI C,0 / CALL 5
        while code.len() + 0x0100 < 0x0200 {
            code.push(0x00);
        }
        code.extend_from_slice(&[0xED, ret]);
        let mut bus = CpmBus::default();
        bus.load(&code);
        let mut cpu = Cpu::with_kind(CpuKind::Z80);
        run_cpm(&mut cpu, &mut bus);
        assert!(bus.halted, "RETN/RETI {ret:02X} never returned");
        assert_eq!(
            cpu.a(),
            0x77,
            "RETN/RETI {ret:02X} returned to the sentinel"
        );
        if di {
            assert!(!cpu.int_enabled(), "RETI {ret:02X} copied IFF2=0 to IFF1");
        }
    }
}

/// ADD/ADC/SBC HL,rr on the flag model pinned by ground truth: ADD leaves
/// S/Z/P alone (H = carry from bit 11 = low-12-bit overflow, C = carry out,
/// N = 0); ADC/SBC set S/Z from the 16-bit result, P/V = 16-bit signed
/// overflow, H = the bit-11 carry/borrow INCLUDING the carry-in (ADC: 1 when
/// (hl&0xFFF)+(q&0xFFF)+C > 0xFFF; SBC: 1 when (hl&0xFFF) < (q&0xFFF)+C —
/// SingleStepTests ed 42/52/62/72 (4000/4000) and ZEXALL's adc16 group pin
/// it; the old no-borrow-polarity SBC H was the pre-ground-truth model),
/// N = 0/1, C = carry/borrow.
/// Cases: ADD HL,BC 1234+0001 (P2: S kept, C reset); ADD HL,SP F000+FF00
/// (C=1, H=0); ADC HL,DE 7FFF+0001+1 = 8001 (overflow, H=1 from the
/// low-12 overflow); ADC HL,HL FFFF+FFFF (C=1, H=1, no overflow); SBC
/// HL,BC 0000-0001 (C=1, H=1: 000 < 001+0 borrows, no overflow); SBC HL,SP
/// 8000-FF00 (res 8100, C=1, H=1: 800 < F00); SBC HL,HL 8000-8000 (res 0,
/// Z=1, H=0: 800 !< 800, no borrow).
#[test]
fn add_adc_sbc_hl_all_pairs() {
    // (op, hl, operand-setup, preset, res, want flags)
    type Case = (u8, u16, Vec<u8>, Vec<u8>, u16, u8);
    let cases: &[Case] = &[
        (0x09, 0x1234, lxi(0, 0x0001), p2(), 0x1235, 0x80),
        (0x39, 0xF000, vec![], p3(), 0xEF00, 0x01), // ADD HL,SP = 0FF00h
        (0x5A, 0x7FFF, lxi(1, 0x0001), p1(), 0x8001, 0x94),
        (0x6A, 0xFFFF, vec![], p3(), 0xFFFE, 0x91), // HL+HL, carry-in 0
        (0x42, 0x0000, lxi(0, 0x0001), p3(), 0xFFFF, 0x91),
        (0x72, 0x8000, vec![], p3(), 0x8100, 0x91), // SP = 0FF00h
        (0x62, 0x8000, vec![], p3(), 0x0000, 0x40), // HL-HL, carry-in 0
    ];
    for (op, hl, ops, preset, res, want) in cases {
        let mut setup = preset.clone();
        setup.extend_from_slice(&lxi(2, *hl));
        setup.extend_from_slice(ops);
        let (cpu, mut bus) = run_cpu(&setup, &[0xED, *op], &push_psw());
        assert_eq!(
            ((cpu.h() as u16) << 8) | cpu.l() as u16,
            *res,
            "ED {op:02X}: HL"
        );
        assert_eq!(
            bus.read(F1) & F_MASK,
            *want,
            "ED {op:02X}: flags (got {:02X})",
            bus.read(F1)
        );
    }
}

/// DD/FD CB BIT quirks (SingleStepTests dd/fd cb 46..7e — 10000 cases,
/// 0 mismatches with this model): on b<7 the DD/FD form RESETS S (plain
/// CB keeps it), and X/Y = the effective address IX+d/IY+d's high-byte
/// bits 3/5, not the operand's. ZEXALL's "bit n,(<ix,iy>+1)" group was
/// the last red at 66/67. p2 preset (S,C); BIT keeps C, N=0.
#[test]
fn dd_cb_bit_s_reset_and_xy_from_addr() {
    // (ix, d, operand at ix+d, op byte, want full F)
    let cases: &[(u16, i8, u8, u8, u8)] = &[
        // addr 0x2842, addrhi 0x28: X=Y=1 although the operand's bits
        // 3/5 are 0 — only the address explains the flags. BIT 0, v bit0
        // = 1: Z=P=0, S reset, H=1, C kept.
        (0x27D9, 0x69, 0x01, 0x46, 0x39),
        // BIT 0, v=0x80: bit0=0 -> Z=P=1.
        (0x27D9, 0x69, 0x80, 0x46, 0x7D),
        // BIT 7, v=0x01: S = bit7 = 0, bit=0 -> Z=P=1.
        (0x27D9, 0x69, 0x01, 0x7E, 0x7D),
        // BIT 7, v=0x80: S=1, Z=P=0.
        (0x27D9, 0x69, 0x80, 0x7E, 0xB9),
    ];
    for &(ix, d, v, op, want) in cases {
        let addr = ix.wrapping_add(d as u16);
        let mut setup = p2();
        setup.extend_from_slice(&[0xDD, 0x21, ix as u8, (ix >> 8) as u8]);
        setup.extend_from_slice(&poke(addr, v));
        let (_, mut bus) = run_cpu(&setup, &[0xDD, 0xCB, d as u8, op], &push_psw());
        assert_eq!(
            bus.read(F1),
            want,
            "DD CB {op:02X} ix={ix:04X} d={d} v={v:02X}: full F (got {:02X})",
            bus.read(F1)
        );
    }
    // Plain CB BIT 0,B (0x40) resets S too (b<7, the tape's 070-072 and
    // the sst cb 40 golden) — p2's S=1 becomes 0.
    let mut setup = p2();
    setup.extend_from_slice(&mvi(0, 0x01));
    let (_, mut bus) = run_cpu(&setup, &[0xCB, 0x40], &push_psw());
    assert_eq!(
        bus.read(F1) & F_MASK,
        0x11,
        "CB 40 resets S (got {:02X})",
        bus.read(F1)
    );
}

/// LD (nn),rr (ED 43/73) and LD rr,(nn) (ED 4B/5B/6B/7B): little-endian
/// transfers that touch no flags (full-byte compare, as for SET/RES).
#[test]
fn ld_nn_rr_and_rr_nn() {
    // ED 63: LD (nn),HL with HL=1234h.
    let mut setup = p2();
    setup.extend_from_slice(&lxi(2, 0x1234));
    let (_, mut bus) = run_cpu(
        &setup,
        &[0xED, 0x63, NN as u8, (NN >> 8) as u8],
        &push_psw(),
    );
    assert_eq!(bus.read(NN), 0x34, "LD (nn),HL lo");
    assert_eq!(bus.read(NN + 1), 0x12, "LD (nn),HL hi");
    assert_eq!(bus.read(F1), 0x81, "LD (nn),HL flags untouched");
    // ED 43: LD (nn),BC with BC=ABCDh.
    let mut setup = p3();
    setup.extend_from_slice(&lxi(0, 0xABCD));
    let (_, mut bus) = run_cpu(
        &setup,
        &[0xED, 0x43, NN as u8, (NN >> 8) as u8],
        &push_psw(),
    );
    assert_eq!(bus.read(NN), 0xCD, "LD (nn),BC lo");
    assert_eq!(bus.read(NN + 1), 0xAB, "LD (nn),BC hi");
    assert_eq!(bus.read(F1), 0x10, "LD (nn),BC flags untouched");
    // ED 73: LD (nn),SP (SP = 0FF00h).
    let (_, mut bus) = run_cpu(&p3(), &[0xED, 0x73, NN as u8, (NN >> 8) as u8], &[]);
    assert_eq!(bus.read(NN), 0x00, "LD (nn),SP lo");
    assert_eq!(bus.read(NN + 1), 0xFF, "LD (nn),SP hi");
    // ED 6B: LD HL,(nn) — seed via the 8080 SHLD, then load.
    let mut setup = p3();
    setup.extend_from_slice(&lxi(2, 0x5634));
    setup.extend_from_slice(&[0x22, NN as u8, (NN >> 8) as u8]);
    let (cpu, _) = run_cpu(&setup, &[0xED, 0x6B, NN as u8, (NN >> 8) as u8], &[]);
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        0x5634,
        "LD HL,(nn)"
    );
    // ED 4B: LD BC,(nn); ED 5B: LD DE,(nn).
    let mut setup = p3();
    setup.extend_from_slice(&lxi(2, 0x9EFE));
    setup.extend_from_slice(&[0x22, NN as u8, (NN >> 8) as u8]);
    let (cpu, _) = run_cpu(&setup, &[0xED, 0x4B, NN as u8, (NN >> 8) as u8], &[]);
    assert_eq!((cpu.b(), cpu.c()), (0x9E, 0xFE), "LD BC,(nn)");
    let mut setup = p3();
    setup.extend_from_slice(&lxi(2, 0x7F11));
    setup.extend_from_slice(&[0x22, NN as u8, (NN >> 8) as u8]);
    let (cpu, _) = run_cpu(&setup, &[0xED, 0x5B, NN as u8, (NN >> 8) as u8], &[]);
    assert_eq!((cpu.d(), cpu.e()), (0x7F, 0x11), "LD DE,(nn)");
    // ED 7B: LD SP,(nn) — the next PUSH PSW lands at the new SP.
    let mut setup = p3();
    setup.extend_from_slice(&mvi(7, 0x5A));
    setup.extend_from_slice(&lxi(2, 0x0123));
    setup.extend_from_slice(&[0x22, NN as u8, (NN >> 8) as u8]);
    let (_, mut bus) = run_cpu(
        &setup,
        &[0xED, 0x7B, NN as u8, (NN >> 8) as u8],
        &push_psw(),
    );
    assert_eq!(bus.read(0x0122), 0x5A, "LD SP,(nn) moved the stack (A)");
    assert_eq!(bus.read(0x0121), 0x10, "LD SP,(nn) moved the stack (F)");
}

/// IN r,(C) (ED 40/78), IN 0,(C) (ED 70, discard) and OUT (C),r /
/// OUT (C),0 (ED 41/71): S/Z/P from the input byte, H=0, N=0, C untouched;
/// the OUT family touches no flags and changes no register.
#[test]
fn in_out_c_flags_and_data() {
    // IN B,(C): port value 80h -> S=1, P=0 (odd), H=0, C kept from P1.
    let mut setup = p1();
    setup.extend_from_slice(&lxi(0, 0x3456));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0x40], &push_psw(), 0x80);
    assert_eq!(cpu.b(), 0x80, "IN B,(C) loaded B");
    assert_eq!(cpu.c(), 0x56, "IN B,(C) kept C");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x81, "IN B,(C) flags");
    // IN A,(C): port value 00h -> Z=1, P=1, H=0, C=0 kept from P3.
    let mut setup = p3();
    setup.extend_from_slice(&lxi(0, 0x1234));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0x78], &push_psw(), 0x00);
    assert_eq!(cpu.a(), 0x00, "IN A,(C) loaded A");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x44, "IN A,(C) flags");
    // IN 0,(C): no register loads; FFh -> S=1, P=1 (even), H=0, C kept
    // from P2.
    let mut setup = p2();
    setup.extend_from_slice(&lxi(0, 0x1234));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0x70], &push_psw(), 0xFF);
    assert_eq!((cpu.b(), cpu.c()), (0x12, 0x34), "IN 0,(C) loaded nothing");
    assert_eq!(
        bus.cpm.read(F1) & F_MASK,
        0x85,
        "IN 0,(C) flags from the byte"
    );
    // OUT (C),B: port 56h gets 77h; flags and registers untouched.
    let mut setup = p1();
    setup.extend_from_slice(&lxi(0, 0x3456));
    setup.extend_from_slice(&mvi(0, 0x77));
    let (_, mut bus) = run_io(&setup, &[0xED, 0x41], &push_psw(), 0);
    assert_eq!(bus.outs, vec![(0x56, 0x77)], "OUT (C),B wrote port 56h");
    assert_eq!(bus.cpm.read(F1), 0x51, "OUT (C),B flags untouched");
    // OUT (C),0: the byte 00h goes out; no flags, no registers.
    let (_, mut bus) = run_io(&p3(), &[0xED, 0x71], &push_psw(), 0);
    assert_eq!(bus.outs, vec![(0x00, 0x00)], "OUT (C),0 wrote 00h");
    assert_eq!(bus.cpm.read(F1), 0x10, "OUT (C),0 flags untouched");
}

/// LDI/LDD (+ LDIR/LDDR): the byte moves (HL) -> (DE), HL/DE step, BC
/// decrements; flags H=0, N=0, P/V = BC != 0 after the decrement, S/Z/C
/// untouched. P1 (Z,H,P,C) becomes Z,P,C for a nonzero BC and plain Z,C
/// when BC hits 0; P3 becomes just P.
#[test]
fn ldi_ldd_block_moves() {
    // LDI: one byte, BC=3 -> 2 (P/V=1).
    let mut setup = p1();
    setup.extend_from_slice(&poke(DATA, 0x5A));
    setup.extend_from_slice(&lxi(2, DATA));
    setup.extend_from_slice(&lxi(1, DST));
    setup.extend_from_slice(&lxi(0, 3));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xA0], &push_psw());
    assert_eq!(bus.read(DST), 0x5A, "LDI moved the byte");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 1,
        "LDI HL++"
    );
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST + 1,
        "LDI DE++"
    );
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 2, "LDI BC--");
    assert_eq!(bus.read(F1) & F_MASK, 0x45, "LDI flags (H=0, P/V=1)");
    // LDD: one byte backwards, BC=3 -> 2.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA + 1, 0xA5));
    setup.extend_from_slice(&lxi(2, DATA + 1));
    setup.extend_from_slice(&lxi(1, DST));
    setup.extend_from_slice(&lxi(0, 3));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xA8], &push_psw());
    assert_eq!(bus.read(DST), 0xA5, "LDD moved the byte");
    assert_eq!(((cpu.h() as u16) << 8) | cpu.l() as u16, DATA, "LDD HL--");
    assert_eq!(
        ((cpu.d() as u16) << 8) | cpu.e() as u16,
        DST - 1,
        "LDD DE--"
    );
    assert_eq!(bus.read(F1) & F_MASK, 0x04, "LDD flags (P3, P/V=1)");
    // LDIR: three bytes, BC -> 0 (P/V=0).
    let mut setup = p1();
    setup.extend_from_slice(&poke(DATA, 0x11));
    setup.extend_from_slice(&poke(DATA + 1, 0x22));
    setup.extend_from_slice(&poke(DATA + 2, 0x33));
    setup.extend_from_slice(&lxi(2, DATA));
    setup.extend_from_slice(&lxi(1, DST));
    setup.extend_from_slice(&lxi(0, 3));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xB0], &push_psw());
    assert_eq!(
        (bus.read(DST), bus.read(DST + 1), bus.read(DST + 2)),
        (0x11, 0x22, 0x33),
        "LDIR moved three bytes"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 3,
        "LDIR HL"
    );
    assert_eq!(((cpu.d() as u16) << 8) | cpu.e() as u16, DST + 3, "LDIR DE");
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 0, "LDIR BC=0");
    assert_eq!(bus.read(F1) & F_MASK, 0x41, "LDIR flags (P/V=0)");
    // LDDR: two bytes backwards, BC -> 0.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA, 0x7E));
    setup.extend_from_slice(&poke(DATA + 1, 0x8D));
    setup.extend_from_slice(&lxi(2, DATA + 1));
    setup.extend_from_slice(&lxi(1, DST + 1));
    setup.extend_from_slice(&lxi(0, 2));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xB8], &push_psw());
    assert_eq!(
        (bus.read(DST + 1), bus.read(DST)),
        (0x8D, 0x7E),
        "LDDR moved two bytes backwards"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA - 1,
        "LDDR HL"
    );
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 0, "LDDR BC=0");
    assert_eq!(bus.read(F1) & F_MASK, 0x00, "LDDR flags (P3, P/V=0)");
}

/// CPI/CPD (+ CPIR/CPDR): tmp = A-(HL) sets S/Z; H = the bit-3 borrow of
/// that subtract (the fixture ZEXDOC's hardware rule, pinned by the cpi1/
/// cpd1 group CRCs passing on the fixture ROM — not the 8080-style
/// no-borrow AC model), N=1 (hardwired), P/V = BC != 0 after the
/// decrement, C untouched; HL steps, BC decrements, A unchanged. The
/// repeats stop early on a match (Z) or BC=0. Match cases: 5A-5A = 00 ->
/// Z=1, H=0 (no borrow, equal nibbles), S=0; mismatch 10-11 = FF ->
/// S=1, H=1 (bit-3 borrow 0 < 1), Z=0.
#[test]
fn cpi_cpd_compare_and_repeat() {
    let seed4 = || {
        let mut s = poke(DATA, 0x11);
        s.extend_from_slice(&poke(DATA + 1, 0x22));
        s.extend_from_slice(&poke(DATA + 2, 0x5A));
        s.extend_from_slice(&poke(DATA + 3, 0x99));
        s
    };
    // CPI match: P1 -> Z,P/V,C = 0x45 (H=0: no borrow on a match).
    let mut setup = p1();
    setup.extend_from_slice(&poke(DATA, 0x5A));
    setup.extend_from_slice(&mvi(7, 0x5A));
    setup.extend_from_slice(&lxi(2, DATA));
    setup.extend_from_slice(&lxi(0, 4));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xA1], &push_psw());
    assert_eq!(cpu.a(), 0x5A, "CPI kept A");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 1,
        "CPI HL++"
    );
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 3, "CPI BC--");
    assert_eq!(bus.read(F1) & F_MASK, 0x45, "CPI match flags");
    // CPI mismatch (0x10 vs 0x11 = FFh): P3 -> S=1, H=1 (bit-3 borrow),
    // P/V=1, C=0 kept.
    let mut setup = p3();
    setup.extend_from_slice(&seed4());
    setup.extend_from_slice(&mvi(7, 0x10));
    setup.extend_from_slice(&lxi(2, DATA));
    setup.extend_from_slice(&lxi(0, 4));
    let (_, mut bus) = run_cpu(&setup, &[0xED, 0xA1], &push_psw());
    assert_eq!(bus.read(F1) & F_MASK, 0x94, "CPI mismatch flags");
    // CPD match backwards: P1 -> 0x45, HL--.
    let mut setup = p1();
    setup.extend_from_slice(&poke(DATA, 0x5A));
    setup.extend_from_slice(&mvi(7, 0x5A));
    setup.extend_from_slice(&lxi(2, DATA));
    setup.extend_from_slice(&lxi(0, 4));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xA9], &push_psw());
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA - 1,
        "CPD HL--"
    );
    assert_eq!(bus.read(F1) & F_MASK, 0x45, "CPD match flags");
    // CPIR: match at DATA+2 — the matching pass still steps HL and
    // decrements BC before the stop, so HL=DATA+3, BC=1; P1 -> 0x45.
    let mut setup = p1();
    setup.extend_from_slice(&seed4());
    setup.extend_from_slice(&mvi(7, 0x5A));
    setup.extend_from_slice(&lxi(2, DATA));
    setup.extend_from_slice(&lxi(0, 4));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xB1], &push_psw());
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 3,
        "CPIR stopped"
    );
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 1, "CPIR BC");
    assert_eq!(bus.read(F1) & F_MASK, 0x45, "CPIR match flags");
    // CPDR: scan back from DATA+3, match at DATA+2 -> HL=DATA+1, BC=2
    // (same rule); P3 -> 0x44 (C=0 kept, H=0 on the match).
    let mut setup = p3();
    setup.extend_from_slice(&seed4());
    setup.extend_from_slice(&mvi(7, 0x5A));
    setup.extend_from_slice(&lxi(2, DATA + 3));
    setup.extend_from_slice(&lxi(0, 4));
    let (cpu, mut bus) = run_cpu(&setup, &[0xED, 0xB9], &push_psw());
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 1,
        "CPDR stopped"
    );
    assert_eq!(((cpu.b() as u16) << 8) | cpu.c() as u16, 2, "CPDR BC");
    assert_eq!(bus.read(F1) & F_MASK, 0x44, "CPDR match flags (C=0 kept)");
}

/// INI/IND (+ INIR/INDR): the port byte goes to (HL), HL steps, B
/// decrements AFTER the I/O access; flags from the CPCWiki formulas:
/// N = tmp.7 (hardwired here), S/Z from the new B, P/V = parity of
/// (tmp2&7) ^ B_new with tmp2 = tmp + ((C +/- 1) & 0xFF), H = C = (tmp2 >
/// 255). INI: 0xAB + 0x57 = 0x102 -> H=C=1, P/V = parity(2 ^ 33h) = 0.
/// INIR with C=0FFh: tmp2 = 0x11, no carries, B=0 -> Z=1.
#[test]
fn ini_ind_block_input() {
    // INI: B=34h -> 33h, C=56h: tmp2 = 0xAB + 0x57 = 0x102.
    let mut setup = p3();
    setup.extend_from_slice(&lxi(0, 0x3456));
    setup.extend_from_slice(&lxi(2, DATA));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0xA2], &push_psw(), 0xAB);
    assert_eq!(bus.cpm.read(DATA), 0xAB, "INI stored the port byte");
    assert_eq!(bus.ins, vec![0x56], "INI read port 56h");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 1,
        "INI HL++"
    );
    assert_eq!(cpu.b(), 0x33, "INI B--");
    assert_eq!(cpu.c(), 0x56, "INI kept C");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x11, "INI flags (H=C=1)");
    // IND: B=34h -> 33h: tmp2 = 0xCD + 0x55 = 0x122 -> H=C=1, P/V=0.
    let mut setup = p3();
    setup.extend_from_slice(&lxi(0, 0x3456));
    setup.extend_from_slice(&lxi(2, DATA));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0xAA], &push_psw(), 0xCD);
    assert_eq!(bus.cpm.read(DATA), 0xCD, "IND stored the port byte");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA - 1,
        "IND HL--"
    );
    assert_eq!(cpu.b(), 0x33, "IND B--");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x11, "IND flags (H=C=1)");
    // INIR: B=3 -> 0, C=0FFh: tmp2 = 0x11 + 0x00 -> no carries, P/V =
    // parity(1 ^ 0) = 0, Z=1.
    let mut setup = p3();
    setup.extend_from_slice(&lxi(0, 0x03FF));
    setup.extend_from_slice(&lxi(2, DATA));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0xB2], &push_psw(), 0x11);
    assert_eq!(
        (
            bus.cpm.read(DATA),
            bus.cpm.read(DATA + 1),
            bus.cpm.read(DATA + 2)
        ),
        (0x11, 0x11, 0x11),
        "INIR stored three bytes"
    );
    assert_eq!(bus.ins, vec![0xFF, 0xFF, 0xFF], "INIR read the port thrice");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 3,
        "INIR HL"
    );
    assert_eq!(cpu.b(), 0x00, "INIR B=0");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x40, "INIR flags (Z=1)");
}

/// OUTI/OUTD (+ OUTIR/OTDR): B decrements BEFORE the I/O access; the port
/// byte is (HL), HL steps; flags from the same formulas with tmp2 = tmp +
/// L, L read after the HL update (the Effect column's order). OUTI:
/// 0x77 + 0x01 = 0x78 -> no carries, P/V = parity(0 ^ 33h) = 1. OUTDR:
/// 0x22 + 0xFF = 0x121 -> H=C=1, B=0 -> Z=1.
#[test]
fn outi_outd_block_output() {
    // OUTI: B=34h -> 33h: port 56h gets 77h, HL 2000 -> 2001.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA, 0x77));
    setup.extend_from_slice(&lxi(0, 0x3456));
    setup.extend_from_slice(&lxi(2, DATA));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0xA3], &push_psw(), 0);
    assert_eq!(bus.outs, vec![(0x56, 0x77)], "OUTI wrote port 56h");
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 1,
        "OUTI HL++"
    );
    assert_eq!(cpu.b(), 0x33, "OUTI B--");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x04, "OUTI flags (P/V=1)");
    // OUTD: B=34h -> 33h, HL 2001 -> 2000: tmp2 = 0x88 + 0x00 -> P/V =
    // parity(0 ^ 33h) = 1.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA + 1, 0x88));
    setup.extend_from_slice(&lxi(0, 0x3456));
    setup.extend_from_slice(&lxi(2, DATA + 1));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0xAB], &push_psw(), 0);
    assert_eq!(bus.outs, vec![(0x56, 0x88)], "OUTD wrote port 56h");
    assert_eq!(((cpu.h() as u16) << 8) | cpu.l() as u16, DATA, "OUTD HL--");
    assert_eq!(cpu.b(), 0x33, "OUTD B--");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x04, "OUTD flags (P/V=1)");
    // OUTIR: B=3 -> 0, C=0FFh: three writes of the three source bytes;
    // final L=0x03: tmp2 = 0x14 -> no carries, P/V = parity(4 ^ 0) = 0,
    // Z=1.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA, 0x11));
    setup.extend_from_slice(&poke(DATA + 1, 0x11));
    setup.extend_from_slice(&poke(DATA + 2, 0x11));
    setup.extend_from_slice(&lxi(0, 0x03FF));
    setup.extend_from_slice(&lxi(2, DATA));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0xB3], &push_psw(), 0);
    assert_eq!(
        bus.outs,
        vec![(0xFF, 0x11), (0xFF, 0x11), (0xFF, 0x11)],
        "OUTIR wrote three bytes"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA + 3,
        "OUTIR HL"
    );
    assert_eq!(cpu.b(), 0x00, "OUTIR B=0");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x40, "OUTIR flags (Z=1)");
    // OTDR: B=2 -> 0 backwards from 2001: two writes of the two source
    // bytes; final L=0FFh: tmp2 = 0x22 + 0xFF = 0x121 -> H=C=1,
    // P/V = parity(1 ^ 0) = 0, Z=1.
    let mut setup = p3();
    setup.extend_from_slice(&poke(DATA, 0x22));
    setup.extend_from_slice(&poke(DATA + 1, 0x22));
    setup.extend_from_slice(&lxi(0, 0x02FF));
    setup.extend_from_slice(&lxi(2, DATA + 1));
    let (cpu, mut bus) = run_io(&setup, &[0xED, 0xBB], &push_psw(), 0);
    assert_eq!(
        bus.outs,
        vec![(0xFF, 0x22), (0xFF, 0x22)],
        "OTDR wrote two bytes"
    );
    assert_eq!(
        ((cpu.h() as u16) << 8) | cpu.l() as u16,
        DATA - 1,
        "OTDR HL"
    );
    assert_eq!(cpu.b(), 0x00, "OTDR B=0");
    assert_eq!(bus.cpm.read(F1) & F_MASK, 0x51, "OTDR flags (Z,H,C)");
}
