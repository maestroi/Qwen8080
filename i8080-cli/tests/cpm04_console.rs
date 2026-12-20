//! M4 console semantics: with nothing buffered and no keys scheduled, the
//! guest must NEVER see a spurious character from CONIN. BDOS fn 10 calls
//! conin directly (no status poll), so a returned 00h is echoed as `^@` and
//! stored into the command buffer — the pty capture of a boot to the prompt
//! showed exactly that. The emulator answers the open bus (0FFh), which
//! CONIN's `ani 7fh` masks to rubout (7Fh): with an empty buffer BDOS
//! re-reads instead of echoing, so the guest stays clean until a real key
//! arrives. Ground truth: the DRI BDOS's own rubout path (OS3BDOS.ASM
//! `notrub`: blen=0 -> readnx, no echo, no store).

use i8080_cli::boot::BootMachine;
use std::path::PathBuf;

fn image(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("opencode-cpm04-console-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, i8080_cli::mkdisk::build_image()).unwrap();
    p
}

#[test]
fn the_guest_never_sees_a_spurious_console_zero() {
    let mut m = BootMachine::new(&image("console.img"), None).unwrap();
    let mut out: Vec<u8> = Vec::new();
    for _ in 0..1_000_000 {
        m.step().unwrap();
        out.extend(m.bus.take_output());
        // The prompt must appear, and no control-echo garbage may follow it
        // (a spurious 00h echoes as '^' '@'; fail fast on it).
        if out.contains(&b'^') || out.contains(&0) {
            panic!(
                "the guest echoed a spurious console char: {:?}",
                String::from_utf8_lossy(&out)
            );
        }
    }
    let s = String::from_utf8_lossy(&out).into_owned();
    assert!(s.contains("A>"), "no prompt within the step budget: {s:?}");
    assert!(
        !s.contains('^') && !out.contains(&0),
        "spurious console char reached the guest: {s:?}"
    );
}
