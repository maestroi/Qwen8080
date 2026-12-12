//! Integration tests for i8080-core's public API.
//!
//! Expected opcodes/semantics come from the reference material
//! (.git/openloop-ref/8080a-table.html): MVI A,dd = 3E dd; LXI D,dddd = 11 dd
//! dd (little endian); CALL aaaa = CD dd dd; RET = C9; HLT = 76; NOP = 00.

use i8080_core::{Bdos, BdosResult, Bus, Cpu, FRAME_CYCLES, Keys, Machine};

/// Load `prog` at 0100h, run it, return the final CPU state.
fn run(prog: &[u8], extra: &[(u16, u8)], max_steps: usize) -> Cpu {
    let mut m = Machine::new_simple();
    for (i, &b) in prog.iter().enumerate() {
        m.write(0x0100 + i as u16, b);
    }
    for &(addr, v) in extra {
        m.write(addr, v);
    }
    m.cpu_mut().sp = 0xFFFE;
    for _ in 0..max_steps {
        if m.halted() {
            break;
        }
        m.step();
    }
    *m.cpu()
}

#[test]
fn executes_mvi_lxi_call_ret_hlt() {
    // 0100: MVI A,0FH        3E 0F
    // 0102: LXI D,1234H      11 34 12
    // 0105: CALL 2050H       CD 50 20   (2050: RET)
    // 0108: HLT              76
    let prog = [0x3E, 0x0F, 0x11, 0x34, 0x12, 0xCD, 0x50, 0x20, 0x76];
    let cpu = run(&prog, &[(0x2050, 0xC9)], 16);
    assert_eq!(cpu.a, 0x0F, "MVI A,0FH must load A");
    assert_eq!((cpu.d, cpu.e), (0x12, 0x34), "LXI D,1234H must load DE");
    assert_eq!(cpu.pc, 0x0108, "CALL must return to the next instruction");
    assert_eq!(cpu.sp, 0xFFFE, "CALL/RET must restore SP");
}

#[test]
fn step_reports_documented_cycle_counts() {
    // NOP = 4 cycles, HLT = 7 cycles (8080a-table.html).
    let mut m = Machine::new_simple();
    m.write(0x0100, 0x00); // NOP
    m.write(0x0101, 0x76); // HLT
    assert_eq!(m.step(), 4, "NOP is 4 cycles");
    assert_eq!(m.step(), 7, "HLT is 7 cycles");
    assert!(m.halted(), "HLT halts the machine");
}

#[test]
fn space_invaders_machine_has_video_ram_and_frame_budget() {
    let mut m = Machine::space_invaders();
    // Video RAM 2400-3FFF is writable and readable (GOAL.md memory map).
    m.write(0x2400, 0xA5);
    assert_eq!(m.read(0x2400), 0xA5);
    m.write(0x3FFF, 0x5A);
    assert_eq!(m.read(0x3FFF), 0x5A);
    // Work RAM 2000-23FF exists too.
    m.write(0x2000, 0x3C);
    assert_eq!(m.read(0x2000), 0x3C);
    // A frame consumes the documented cycle budget (stub interrupt timing).
    assert_eq!(m.run_frame(&Keys::default()), FRAME_CYCLES);
}

/// BDOS hook that records fn 2 chars and fn 9 `$`-strings, exits on fn 0.
/// Mirrors the CLI runner's stdout wiring, but captures into a shared buffer.
#[derive(Default)]
struct RecordingBdos {
    out: std::rc::Rc<std::cell::RefCell<Vec<u8>>>,
}

impl Bdos for RecordingBdos {
    fn call(&mut self, machine: &mut Machine, func: u8) -> BdosResult {
        match func {
            0 => BdosResult::Exit,
            2 => {
                let e = machine.cpu().e;
                self.out.borrow_mut().push(e);
                BdosResult::Continue
            }
            9 => {
                let (d, e) = {
                    let c = *machine.cpu();
                    (c.d, c.e)
                };
                let mut addr = ((d as u16) << 8) | e as u16;
                loop {
                    let ch = machine.read(addr);
                    if ch == b'$' {
                        break;
                    }
                    self.out.borrow_mut().push(ch);
                    addr = addr.wrapping_add(1);
                }
                BdosResult::Continue
            }
            _ => BdosResult::Continue,
        }
    }
}

#[test]
fn bdos_hook_prints_skeleton_string_and_exits() {
    // The committed games/skeleton.asm sequence: print "SKELETON-OK\r\n" via
    // BDOS fn 9, then exit via fn 0. Encodings per 8080a-table.html.
    let prog = [
        0x0E, 0x09, // MVI C,09H
        0x11, 0x0E, 0x01, // LXI D,MSG (MSG = 010EH)
        0xCD, 0x05, 0x00, // CALL 0005H -> fn 9
        0x0E, 0x00, // MVI C,00H
        0xCD, 0x05, 0x00, // CALL 0005H -> fn 0 exit
        0x76, // HLT
        // MSG at 010EH:
        b'S', b'K', b'E', b'L', b'E', b'T', b'O', b'N', b'-', b'O', b'K', 0x0D, 0x0A, b'$',
    ];
    let mut m = Machine::new_simple();
    for (i, &b) in prog.iter().enumerate() {
        m.write(0x0100 + i as u16, b);
    }
    m.cpu_mut().sp = 0xFFFE;
    let out = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    m.set_bdos(Box::new(RecordingBdos {
        out: out.clone(),
    }));
    for _ in 0..64 {
        if m.halted() {
            break;
        }
        m.step();
    }
    assert!(m.halted(), "BDOS fn 0 must halt the machine");
    assert_eq!(
        *out.borrow(),
        b"SKELETON-OK\r\n".to_vec(),
        "BDOS fn 9 must print the $-terminated string"
    );
}

#[test]
fn mov_copies_registers_and_through_hl() {
    // 0100 LXI H,3000H / 0103 MVI M,55H / 0105 MOV A,M / 0106 MOV B,A /
    // 0107 MVI A,0AAH / 0109 MOV M,A / 010A HLT  (encodings per 8080a-table)
    let prog = [
        0x21, 0x00, 0x30, 0x36, 0x55, 0x7E, 0x47, 0x3E, 0xAA, 0x77, 0x76,
    ];
    let mut m = Machine::new_simple();
    for (i, &b) in prog.iter().enumerate() {
        m.write(0x0100 + i as u16, b);
    }
    m.cpu_mut().sp = 0xFFFE;
    for _ in 0..16 {
        if m.halted() {
            break;
        }
        m.step();
    }
    assert!(m.halted(), "HLT must halt");
    let cpu = *m.cpu();
    assert_eq!(cpu.a, 0xAA, "MVI A,0AAH must leave A=0AAH after MOV M,A");
    assert_eq!(cpu.b, 0x55, "MOV A,M then MOV B,A must copy 55H");
    assert_eq!(m.read(0x3000), 0xAA, "MOV M,A must store into (HL)");
}