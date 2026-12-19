//! M9 — interrupts as UM0080 (the Z80 Programmer's Manual, in
//! .git/openloop-ref/z80-documented.pdf) describes them: a maskable INT is
//! accepted only while IFF1 is set (the DI/EI flip-flop — FB (EI) sets
//! IFF1 = IFF2 = 1 at once per the sst corpus, overriding UM0080's
//! deferred-EI model for this core; DI immediate) in every mode (IM 0: the device's restart
//! opcode on the bus; IM 1: 0038h; IM 2: the word read from the vector table
//! at (I << 8) | vector); acceptance
//! clears IFF1 (IFF2 kept — LD A,I reports it) and pushes the return
//! address; the non-maskable interrupt goes to 0066h regardless of IFF1 and
//! preempts a pending maskable one; R's lower 7 bits increment with every
//! instruction fetch (one per instruction here, per UM0080's fetch rule)
//! with bit 7 untouched; I round-trips through LD I,A / LD A,I.
//!
//! Ground truth: UM0080's interrupt chapter (vector tables 0038h/0066h,
//! IFF1 cleared on maskable acceptance, IFF2 reported by LD A,I / LD A,R,
//! R incremented on opcode fetches) — the same model the core's ED group
//! (M5) already implements for the mode/I/R/IFF2 registers.

use i8080_core::{Bus, Cpu, CpuKind};

/// A 64K RAM bus (no ports — the vector rides `request_irq` directly).
struct Ram(Vec<u8>);

impl Ram {
    fn load(&mut self, addr: u16, bytes: &[u8]) {
        for (i, b) in bytes.iter().enumerate() {
            self.0[(addr + i as u16) as usize] = *b;
        }
    }
}

impl Bus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0[addr as usize] = v;
    }
}

/// `code` at 0000h on a fresh Z80 (pc 0000h, sp 0000h, IFF1 off), stepped
/// `n` times.
fn run(code: &[u8], n: usize) -> (Cpu, Ram) {
    let mut ram = Ram(vec![0; 65536]);
    ram.load(0, code);
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    for _ in 0..n {
        cpu.step(&mut ram);
    }
    (cpu, ram)
}

/// LXI SP,0FF00h — the stack pointer every acceptance check starts from.
const SP_INIT: u16 = 0xFF00;
const SP_AFTER: u16 = SP_INIT.wrapping_sub(2);

#[test]
fn im1_maskable_accepted_when_enabled() {
    // LXI SP,0FF00h; IM 1; FB; NOP — FB enabled at once (sst corpus).
    let (mut cpu, mut ram) = run(&[0x31, 0x00, 0xFF, 0xED, 0x56, 0xFB, 0x00], 4);
    assert!(cpu.int_enabled(), "FB enabled at once (sst corpus)");
    assert_eq!(cpu.pc(), 0x0007);
    assert_eq!(cpu.sp(), SP_INIT);
    cpu.request_irq(0x00);
    assert!(cpu.service_irq(&mut ram), "IM 1 interrupt must be accepted");
    assert_eq!(cpu.pc(), 0x0038, "IM 1 vectors to 0038h (UM0080)");
    assert_eq!(cpu.sp(), SP_AFTER);
    assert_eq!(ram.read(SP_AFTER), 0x07, "return address pushed, low byte");
    assert_eq!(ram.read(SP_AFTER + 1), 0x00, "return address pushed, high");
    assert!(!cpu.int_enabled(), "acceptance clears IFF1");
    assert!(!cpu.irq_pending(), "the request was taken");
    // A further request stays pending while IFF1 is clear.
    cpu.request_irq(0x00);
    assert!(!cpu.service_irq(&mut ram), "disabled: not accepted");
    assert!(cpu.irq_pending());
    assert_eq!(cpu.pc(), 0x0038);
}

#[test]
fn im2_calls_to_the_word_in_the_vector_table() {
    // LXI SP; MVI A,42h; LD I,A; IM 2; EI; NOP
    let code = [
        0x31, 0x00, 0xFF, 0x3E, 0x42, 0xED, 0x47, 0xED, 0x5E, 0xFB, 0x00,
    ];
    let (mut cpu, mut ram) = run(&code, 6);
    assert_eq!(cpu.i(), 0x42, "LD I,A stored");
    assert_eq!(cpu.im(), 2);
    assert_eq!(cpu.pc(), 0x000B);
    // The table entry at (I << 8) | 0x11 = 0x4211 holds the handler word.
    ram.load(0x4211, &[0x34, 0x12]);
    cpu.request_irq(0x11);
    assert!(cpu.service_irq(&mut ram), "IM 2 interrupt must be accepted");
    assert_eq!(
        cpu.pc(),
        0x1234,
        "IM 2 calls to the word read from the table at (I << 8) | vector (UM0080)"
    );
    assert_eq!(ram.read(SP_AFTER), 0x0B);
    assert_eq!(ram.read(SP_AFTER + 1), 0x00);
    assert!(!cpu.int_enabled());
}

#[test]
fn im0_accepts_the_devices_restart_opcode() {
    // LXI SP; IM 0; EI; NOP — the device supplies RST 8 (0CFh) on INTA.
    let (mut cpu, mut ram) = run(&[0x31, 0x00, 0xFF, 0xED, 0x46, 0xFB, 0x00], 4);
    assert_eq!(cpu.im(), 0);
    cpu.request_irq(0xCF);
    assert!(cpu.service_irq(&mut ram), "IM 0 interrupt must be accepted");
    assert_eq!(cpu.pc(), 0x0008, "IM 0 runs the device's restart opcode");
    assert_eq!(ram.read(SP_AFTER), 0x07);
    assert_eq!(ram.read(SP_AFTER + 1), 0x00);
}

#[test]
fn maskable_fb_enables_at_once_di_immediate() {
    // Power-on IFF1 = 0: a request stays pending, nothing is accepted.
    let (mut cpu, mut ram) = run(&[0x31, 0x00, 0xFF], 1);
    assert!(!cpu.int_enabled());
    cpu.request_irq(0xCF);
    assert!(!cpu.service_irq(&mut ram), "disabled: not accepted");
    assert!(cpu.irq_pending(), "the request stays pending");
    assert_eq!(cpu.pc(), 0x0003);
    // FB (EI) sets IFF1 = IFF2 = 1 in its own instruction — the sst
    // fb/dd fb/fd fb goldens (tests/sst_fb_ei.rs) override UM0080's
    // deferred-EI model for this core: the request is accepted right away.
    let (mut cpu, mut ram) = run(&[0x31, 0x00, 0xFF, 0xED, 0x56, 0xFB], 3);
    assert!(cpu.int_enabled(), "FB enables at once");
    assert!(cpu.iff2(), "FB sets IFF2 at once");
    cpu.request_irq(0xCF);
    assert!(cpu.service_irq(&mut ram), "enabled: accepted");
    assert_eq!(cpu.pc(), 0x0038, "IM 1");
    // FB then DI: DI clears both at once, still rejected.
    let (mut cpu, mut ram) = run(&[0x31, 0x00, 0xFF, 0xED, 0x56, 0xFB, 0xF3], 4);
    assert!(!cpu.int_enabled(), "DI turns them off at once");
    cpu.request_irq(0xCF);
    assert!(!cpu.service_irq(&mut ram));
    assert!(cpu.irq_pending());
}

#[test]
fn nmi_to_0066_even_when_disabled() {
    let (mut cpu, mut ram) = run(&[0x31, 0x00, 0xFF], 1);
    assert!(!cpu.int_enabled());
    cpu.request_nmi();
    assert!(cpu.service_irq(&mut ram), "NMI ignores IFF1 (UM0080)");
    assert_eq!(cpu.pc(), 0x0066, "the NMI vector");
    assert_eq!(ram.read(SP_AFTER), 0x03);
    assert_eq!(ram.read(SP_AFTER + 1), 0x00);
    assert!(!cpu.int_enabled(), "NMI leaves IFF1 alone");
    assert!(!cpu.nmi_pending());
}

#[test]
fn nmi_preempts_a_pending_maskable() {
    let (mut cpu, mut ram) = run(&[0x31, 0x00, 0xFF, 0xED, 0x56, 0xFB, 0x00], 4);
    assert!(cpu.int_enabled());
    cpu.request_irq(0xCF);
    cpu.request_nmi();
    assert!(cpu.service_irq(&mut ram));
    assert_eq!(cpu.pc(), 0x0066, "NMI first");
    assert!(!cpu.nmi_pending());
    assert!(cpu.irq_pending(), "the maskable request stays pending");
    assert!(cpu.int_enabled(), "IFF1 untouched by the NMI");
}

#[test]
fn i_roundtrip_and_iff2_reporting() {
    // LXI SP; MVI A,11h; LD I,A; LD A,I; PUSH AF; EI; NOP; LD A,I; PUSH AF;
    // DI; LD A,I; PUSH AF — P/V tracks IFF2 through all three states.
    let code = [
        0x31, 0x00, 0xFF, 0x3E, 0x11, 0xED, 0x47, 0xED, 0x57, 0xF5, 0xFB, 0x00, 0xED, 0x57, 0xF5,
        0xF3, 0xED, 0x57, 0xF5, 0x76,
    ];
    let (mut cpu, mut ram) = run(&code, 5);
    assert_eq!(cpu.i(), 0x11);
    assert_eq!(cpu.a(), 0x11, "LD A,I loaded");
    assert_eq!(ram.read(SP_AFTER), 0x00, "P/V = IFF2 = 0 after power-on");
    assert_eq!(ram.read(SP_AFTER + 1), 0x11);
    cpu.step(&mut ram); // EI — IFF1 = IFF2 = 1 at once
    cpu.step(&mut ram); // NOP
    assert!(cpu.int_enabled());
    cpu.step(&mut ram); // LD A,I
    cpu.step(&mut ram); // PUSH AF
    assert_eq!(ram.read(0xFEFC), 0x04, "P/V = IFF2 = 1 after EI");
    assert_eq!(ram.read(0xFEFD), 0x11);
    cpu.step(&mut ram); // DI
    cpu.step(&mut ram); // LD A,I
    cpu.step(&mut ram); // PUSH AF
    assert_eq!(ram.read(0xFEFA), 0x00, "P/V = IFF2 = 0 after DI");
    assert_eq!(ram.read(0xFEFB), 0x11);
}

#[test]
fn r_increments_per_fetch_with_bit7_kept() {
    // LXI SP; MVI A,80h; LD R,A; 3 NOPs; LD A,R — after the store, the 3
    // NOP fetches and the ED 5F's TWO fetches (prefix + opcode) each bump
    // R once (UM0080: incremented on M1 fetches); bit 7 is untouched.
    let code = [
        0x31, 0x00, 0xFF, 0x3E, 0x80, 0xED, 0x4F, 0x00, 0x00, 0x00, 0xED, 0x5F,
    ];
    let (cpu, _) = run(&code, 5);
    assert_eq!(cpu.r(), 0x82, "0x80 + the two NOP fetches so far");
    let (cpu, _) = run(&code, 7);
    assert_eq!(cpu.a(), 0x85, "0x80 + 5 fetches (3 NOPs + the load's two)");
    // Wrap: 0FFh stores lower-7 = 7Fh; one NOP and the load's two fetches
    // wrap to 82h.
    let code = [0x31, 0x00, 0xFF, 0x3E, 0xFF, 0xED, 0x4F, 0x00, 0xED, 0x5F];
    let (cpu, _) = run(&code, 4);
    assert_eq!(cpu.r(), 0x80, "lower 7 bits wrapped, bit 7 kept");
    let (cpu, _) = run(&code, 5);
    assert_eq!(cpu.a(), 0x82);
}
