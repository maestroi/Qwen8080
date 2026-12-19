//! The sst adapter's state surface must initialize AND report the Z80
//! shadow register set: SingleStepTests file 08 (EX AF,AF') case
//! "08 0000" (reference: `openloop sst --set z80 --op 08`, run 2026-12-19):
//! initial a=0xc7 f=0x1a af_=0xf647 bc_=0xb54f de_=0xa0ae hl_=0x7f32,
//! after the step a=0xf6 f=0x47 (the old shadow) and af_=0xc71a.
//! Before the fix the adapter could not set the shadow at all (set_state
//! ignored it), so EX AF,AF' left a/f = 0x0000 — 0/1000 cases passed.
use i8080_core::{Bus, Cpu, CpuKind, RegState};

struct Ram(Vec<u8>);
impl Bus for Ram {
    fn read(&mut self, a: u16) -> u8 {
        self.0[a as usize]
    }
    fn write(&mut self, a: u16, v: u8) {
        self.0[a as usize] = v;
    }
}

#[test]
fn ex_af_af_swaps_the_shadow_set_the_state_surface_initialized() {
    let mut ram = Ram(vec![0u8; 65_536]);
    ram.0[0x413d] = 0x08; // EX AF,AF' at the case's pc
    let mut cpu = Cpu::with_kind(CpuKind::Z80);
    cpu.set_state(&RegState {
        pc: 0x413d,
        sp: 0xd16,
        a: 0xc7,
        f: 0x1a,
        b: 0x4f,
        c: 0x6,
        d: 0x5,
        e: 0xef,
        h: 0xe3,
        l: 0xb5,
        ix: 0x2287,
        iy: 0x4255,
    });
    cpu.set_shadow(0xf647, 0xb54f, 0xa0ae, 0x7f32);
    // The shadow must be readable back before the step (the adapter reports it).
    assert_eq!(cpu.shadow_regs(), (0xf647, 0xb54f, 0xa0ae, 0x7f32));
    cpu.step(&mut ram);
    let st = cpu.get_state();
    assert_eq!(st.a, 0xf6, "suite 08 0000: a after EX AF,AF'");
    assert_eq!(st.f, 0x47, "suite 08 0000: f after EX AF,AF'");
    assert_eq!(
        cpu.shadow_regs(),
        (0xc71a, 0xb54f, 0xa0ae, 0x7f32),
        "the old main AF lands in the shadow"
    );
}
