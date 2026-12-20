//! Scoped cause-trace probe for the Castaway loader death (M4c-3;
//! wiki/Castaway Loader Death.md). Means, not a check: `#[ignore]` (a
//! ~8940-frame run). Logs every write to the runtime-built CCxx record and
//! D0F0 sled over frames 8930-8936, captures the regions at the end of
//! frame 8935 and at the first IRQ ack into the sled, and traces pc/sp from
//! the ack for ~1600 T-states.
#![allow(clippy::all)]

use std::fmt::Write as _;

use i8080_cli::spectrum::{run_tape_machine_hooked, TapeTuning};

const FRAME_T: u64 = 69888;

fn dump(buf: &mut String, bus: &i8080_core::SpectrumBus, lo: u16, hi: u16) {
    for a in lo..=hi {
        let _ = write!(buf, "{:04x}:{:02x} ", a, bus.peek(a));
    }
    buf.push('\n');
}

fn capture(m: &i8080_cli::spectrum::SpectrumMachine, t: u64) -> String {
    let mut s = format!(
        "CAP t={t} f={} pc={:04x} sp={:04x}\n",
        t / FRAME_T,
        m.cpu.pc(),
        m.cpu.sp()
    );
    let mut st = String::new();
    for a in (m.cpu.sp()..m.cpu.sp().wrapping_add(16)).rev() {
        let _ = write!(st, "{:04x}:{:02x} ", a, m.bus.peek(a));
    }
    s.push_str("stack: ");
    s.push_str(&st);
    s.push('\n');
    dump(&mut s, &m.bus, 0xCC00, 0xCDF0);
    dump(&mut s, &m.bus, 0xD0E0, 0xD1E0);
    dump(&mut s, &m.bus, 0xB900, 0xB9FF);
    dump(&mut s, &m.bus, 0xBA00, 0xBAFF);
    dump(&mut s, &m.bus, 0xB560, 0xB5A0);
    dump(&mut s, &m.bus, 0xC740, 0xC7A0);
    dump(&mut s, &m.bus, 0x6AC0, 0x6AF0);
    s
}

#[test]
#[ignore]
fn cast_death_window_probe() {
    let rom = include_bytes!("../../roms/48.rom");
    let tape = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/castaway/castaway/castawy.tap");
    let mut log: Vec<String> = Vec::new();
    let mut prev_cc = [0u8; 0x200];
    let mut prev_d0 = [0u8; 0x120];
    let mut armed = false;
    let mut eof_cap: Option<String> = None;
    let mut ack_cap: Option<String> = None;
    let mut ack_t: Option<u64> = None;
    let mut trace: Vec<String> = Vec::new();
    let mut win_trace: Vec<String> = Vec::new();
    let mut hook = |m: &mut i8080_cli::spectrum::SpectrumMachine, t: u64| {
        let frame = t / FRAME_T;
        if t >= 624500000 && t <= 624519200 {
            win_trace.push(format!(
                "WIN t={t} pc={:04x} sp={:04x}",
                m.cpu.pc(),
                m.cpu.sp()
            ));
        }
        if frame >= 8930 {
            armed = true;
        }
        if armed {
            for i in 0..0x200usize {
                let b = m.bus.peek(0xCC00 + i as u16);
                if b != prev_cc[i] {
                    log.push(format!(
                        "CCW t={t} f={frame} pc={:04x} [{:04x}] {:02x}->{:02x}",
                        m.cpu.pc(),
                        0xCC00 + i as u16,
                        prev_cc[i],
                        b
                    ));
                    prev_cc[i] = b;
                }
            }
            for i in 0..0x120usize {
                let b = m.bus.peek(0xD0E0 + i as u16);
                if b != prev_d0[i] {
                    log.push(format!(
                        "D0W t={t} f={frame} pc={:04x} [{:04x}] {:02x}->{:02x}",
                        m.cpu.pc(),
                        0xD0E0 + i as u16,
                        prev_d0[i],
                        b
                    ));
                    prev_d0[i] = b;
                }
            }
        }
        if eof_cap.is_none() && t >= 8935 * FRAME_T + 69870 {
            eof_cap = Some(capture(m, t));
        }
        let pc = m.cpu.pc();
        if ack_t.is_none() && t > 8936 * FRAME_T - 400 && (0xD0F0..=0xD1FF).contains(&pc) {
            ack_t = Some(t);
            ack_cap = Some(capture(m, t));
        }
        if let Some(at) = ack_t {
            if t < at + 1600 {
                trace.push(format!("TR t={t} pc={:04x} sp={:04x}", pc, m.cpu.sp()));
            }
        }
    };
    let machine = run_tape_machine_hooked(
        rom,
        8940,
        &tape,
        &TapeTuning::default(),
        None,
        Some(&mut hook),
    )
    .expect("run");
    let _ = machine;
    drop(hook);
    let mut out = String::new();
    for l in &log {
        out.push_str(l);
        out.push('\n');
    }
    out.push_str(eof_cap.as_deref().unwrap_or("no eof cap\n"));
    out.push_str(ack_cap.as_deref().unwrap_or("no ack cap\n"));
    for l in &win_trace {
        out.push_str(l);
        out.push('\n');
    }
    for l in &trace {
        out.push_str(l);
        out.push('\n');
    }
    std::fs::write(
        format!("/tmp/opencode/cast-probe.txt-{}", std::process::id()),
        &out,
    )
    .expect("write probe log");
    eprintln!(
        "probe: {} write lines, eof={:?}, ack={:?}",
        log.len(),
        eof_cap.is_some(),
        ack_t
    );
}
