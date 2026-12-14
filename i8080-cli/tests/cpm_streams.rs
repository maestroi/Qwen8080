//! fix item: the quick runner must stream console output as it is produced.
//!
//! A hand-assembled .COM (Z80 mode — the outer loop uses DJNZ, a Z80
//! instruction) prints `LINE1`, then spins a ~2.4-billion-cycle delay loop
//! (~10s debug, ~3s release), then prints `LINE2` and halts. The runner must
//! have emitted `LINE1` long before the run finishes — the first line arrives
//! while the guest is still deep in the delay loop, not in an end-loaded
//! dump. On the old batch-at-end runner nothing is written until the run
//! ends (~10s later in debug), so the first line misses the 5s deadline and
//! this test fails.

use std::io::BufRead;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// Hand-assembled at 0100h (opcodes per the 8080/Z80 tables; J cc is
/// absolute, DJNZ is relative):
///
/// ```text
/// 0100: 0E 09        MVI C,9        ; BDOS fn 9
/// 0102: 11 23 01     LXI D,MSG1
/// 0105: CD 05 00     CALL 5         ; prints "LINE1\r\n"
/// 0108: 06 C8        MVI B,200      ; delay: 200 x 8 x ~1.5M cycles
/// 010A: 16 08        MVI D,8
/// 010C: 21 FF FF     LXI H,0FFFFh
/// 010F: 2B           DCX H
/// 0110: 7C           MOV A,H
/// 0111: B5           ORA L
/// 0112: C2 0F 01     JNZ 010F       ; innermost: 65535 iters
/// 0115: 15           DEC D
/// 0116: C2 0C 01     JNZ 010C       ; middle: 8 iters
/// 0119: 10 EF        DJNZ 010A      ; outer: 200 iters
/// 011B: 0E 09        MVI C,9
/// 011D: 11 2B 01     LXI D,MSG2
/// 0120: CD 05 00     CALL 5         ; prints "LINE2\r\n"
/// 0123: 4C 49 4E 45 31 0D 0A 24     MSG1: "LINE1\r\n$"
/// 012B: 4C 49 4E 45 32 0D 0A 24     MSG2: "LINE2\r\n$"
/// 0131: 0E 00        MVI C,0
/// 0133: CD 05 00     CALL 5         ; halt
/// ```
const PROGRAM: [u8; 56] = [
    0x0E, 0x09, 0x11, 0x23, 0x01, 0xCD, 0x05, 0x00, 0x06, 0xC8, 0x16, 0x08, 0x21, 0xFF, 0xFF, 0x2B,
    0x7C, 0xB5, 0xC2, 0x0F, 0x01, 0x15, 0xC2, 0x0C, 0x01, 0x10, 0xEF, 0x0E, 0x09, 0x11, 0x29, 0x01,
    0xCD, 0x05, 0x00, 0x4C, 0x49, 0x4E, 0x45, 0x31, 0x0D, 0x0A, 0x24, 0x4C, 0x49, 0x4E, 0x45, 0x32,
    0x0D, 0x0A, 0x24, 0x0E, 0x00, 0xCD, 0x05, 0x00,
];

#[test]
fn cpm_streams_first_line_before_the_run_ends() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("i8080-stream-{}.com", std::process::id()));
    std::fs::write(&path, PROGRAM).expect("write the temp .COM");

    let mut child = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(["cpm", "--cpu", "z80"])
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn i8080 cpm");
    let stdout = child.stdout.take().expect("stdout pipe");

    // Read the first line on a worker thread so the main thread can bound
    // the wait: the line must arrive within 5s, while the guest is still
    // ~2.4B cycles from the end of its delay loop.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(stdout);
        let mut line = String::new();
        let got = reader.read_line(&mut line);
        let _ = tx.send((got, line));
    });

    let result = rx.recv_timeout(Duration::from_secs(5));
    // The child is still running (delay loop) at this point either way.
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_file(&path);

    let (got, line) = match result {
        Ok(v) => v,
        Err(_) => panic!(
            "no console output within 5s while the run was still going — \
             output is not streamed (batched dump at end?)"
        ),
    };
    let bytes = got.expect("read the first line");
    assert!(bytes > 0, "stdout closed before any output");
    assert_eq!(
        line.trim_end_matches(['\r', '\n']),
        "LINE1",
        "first streamed line is wrong: {line:?}"
    );
}
