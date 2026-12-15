//! Test-only tracer for the HI-TECH compile chain (M5a debugging; not a user
//! feature). Boots a disk image headless with a keys file and logs, on stderr:
//! every console output chunk (with step), every jump to 0100h (a program
//! entry — the CCP/$EXEC load points), every word@6 change, pc-region (pc>>8)
//! transitions, and a sample every `sample` steps. Usage:
//!   chain_trace IMAGE KEYS MAXSTEPS [sample] [watch_lo watch_hi]
use i8080_cli::boot::BootMachine;
use i8080_core::{Bus, CpuKind};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 3 {
        eprintln!("usage: chain_trace IMAGE KEYS MAXSTEPS [sample] [watch_lo watch_hi]");
        std::process::exit(2);
    }
    let image = std::path::Path::new(&a[0]);
    let keys_path = std::path::Path::new(&a[1]);
    let max: u64 = a[2].parse().unwrap();
    let sample: u64 = if a.len() > 3 {
        a[3].parse().unwrap()
    } else {
        200_000
    };
    let watch: Option<(u16, u16)> = if a.len() > 5 {
        Some((
            u16::from_str_radix(&a[4], 16).unwrap(),
            u16::from_str_radix(&a[5], 16).unwrap(),
        ))
    } else {
        None
    };
    let keys = i8080_cli::boot::parse_keys_file(keys_path).expect("keys");
    let mut m = BootMachine::new_with_kind(image, None, CpuKind::Z80).expect("boot");
    m.bus.set_keys(&keys);
    let mut last_region: u16 = 0xFFFF;
    let mut last_w6: u16 = 0xFFFF;
    let mut in0100 = false;
    let mut last_bucket: u16 = 0xFFFF;
    let (wlo, whi) = watch.unwrap_or((0, 0));
    let mut prev: Vec<u8> = if watch.is_some() {
        (wlo..=whi).map(|a| m.bus.read(a)).collect()
    } else {
        Vec::new()
    };
    for step in 1..=max {
        if m.step().is_err() {
            eprintln!("step {step}: budget exhausted");
            break;
        }
        let pc = m.cpu.pc();
        let sp = m.cpu.sp();
        if a.len() > 9
            && step >= a[8].parse::<u64>().unwrap()
            && step <= a[9].parse::<u64>().unwrap()
        {
            let st = m.cpu.get_state();
            eprintln!("step {step} pc={:04X} sp={:04X} a={:02X} f={:02X} b={:02X} c={:02X} d={:02X} e={:02X} h={:02X} l={:02X} ix={:04X} iy={:04X}",
                st.pc, st.sp, st.a, st.f, st.b, st.c, st.d, st.e, st.h, st.l, st.ix, st.iy);
        }
        let bucket = sp >> 8;
        if step > 2 && bucket > 0 && bucket < last_bucket {
            eprintln!("step {step} sp={sp:04X} pc={pc:04X}");
            last_bucket = bucket;
        }
        if watch.is_some()
            && step >= (a.get(6).map(|s| s.parse::<u64>().unwrap()).unwrap_or(0))
            && step
                <= (a
                    .get(7)
                    .map(|s| s.parse::<u64>().unwrap())
                    .unwrap_or(u64::MAX))
        {
            for (i, a) in (wlo..=whi).enumerate() {
                let v = m.bus.read(a);
                if v != prev[i] {
                    eprintln!(
                        "step {step} pc={pc:04X} sp={sp:04X} mem[{a:04X}] {:02X}->{:02X}",
                        prev[i], v
                    );
                    prev[i] = v;
                }
            }
        }
        let region = pc >> 8;
        if region != last_region {
            eprintln!("step {step} pc={pc:04X} region {last_region:04X}->{region:04X}");
            last_region = region;
        }
        if pc == 0x100 && !in0100 {
            in0100 = true;
            eprintln!("step {step}: ENTRY 0100 sp={:04X}", m.cpu.sp());
        }
        if pc != 0x100 {
            in0100 = false;
        }
        let w6 = u16::from(m.bus.read(6)) | (u16::from(m.bus.read(7)) << 8);
        if w6 != last_w6 {
            eprintln!("step {step} word@6 {last_w6:04X}->{w6:04X} pc={pc:04X}");
            last_w6 = w6;
        }
        if step % sample == 0 {
            eprintln!("step {step} pc={pc:04X} sp={:04X} w6={w6:04X}", m.cpu.sp());
        }
        if step % 64 == 0 {
            let out = m.bus.take_output();
            if !out.is_empty() {
                eprintln!("step {step} OUT: {:?}", String::from_utf8_lossy(&out));
            }
        }
    }
    let out = m.bus.take_output();
    eprintln!("last_bucket={last_bucket:04X}");
    if let Some(dump) = a.get(10) {
        let mut all = Vec::new();
        for addr in 0..=0xFFFFu16 {
            all.push(m.bus.read(addr));
        }
        std::fs::write(dump, &all).expect("dump");
        eprintln!("dumped to {dump}");
    }
    eprintln!("final OUT: {:?}", String::from_utf8_lossy(&out));
}
