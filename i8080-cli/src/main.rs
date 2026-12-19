//! i8080: the command-line front end.
//!
//! M3 wires the first real subcommand: `i8080 cpm <file.com>` loads a CP/M
//! program at 0100h, runs it on i8080-core's `CpmBus`/`run_cpm`, and prints
//! everything BDOS printed. A file that is not a .COM program — missing,
//! unreadable, empty, oversized, or with an extension other than .COM —
//! gives a one-line error and exit 1, never a panic. A valid .COM that runs
//! but prints nothing gets a one-line note on stderr instead of silent
//! success. `asm` assembles 8080 source into a binary (M7); `play` runs a
//! game on the Space Invaders machine in the terminal (M10): a braille
//! 112x64 picture at the machine's real 60 fps frame rate, a status line,
//! and Esc back to the game list that bare `i8080` shows on a terminal;
//! `--help` prints the same usage block on stdout and exits 0. The usage
//! block tells the truth about what works — `cpm`, `asm` and `play` are all
//! real commands — and names the no-argument mode (the full-screen game
//! list) plus the game keys, so --help alone teaches how to play.

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
    execute,
    terminal::{
        disable_raw_mode, enable_raw_mode, size as terminal_size, EnterAlternateScreen,
        LeaveAlternateScreen,
    },
};
use i8080_cli::{fit_grid, render_grid, Machine, GRID_COLS, GRID_ROWS};
use i8080_core::Bus;
use std::io::{IsTerminal, Write};
use std::process::ExitCode;
use std::time::{Duration, Instant};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        // Bare `i8080` / `i8080 --cpu 8080|z80`: CP/M at once — `cpm.img` in
        // the current directory, written on first run (never overwritten),
        // then the same session `boot cpm.img` runs, on the selected core.
        // The usage block when there is no terminal to draw on (the
        // piped-stdio contract); an unknown `--cpu` value is the one-line
        // error naming both values, before the terminal check (the `cpm`
        // contract). The game list moved to the explicit `games` command.
        [] => bare_entry(i8080_core::CpuKind::I8080),
        ["--cpu", kind] => match *kind {
            "8080" => bare_entry(i8080_core::CpuKind::I8080),
            "z80" => bare_entry(i8080_core::CpuKind::Z80),
            other => {
                eprintln!("i8080: --cpu wants 8080 or z80, got '{other}'");
                ExitCode::FAILURE
            }
        },
        ["--help"] | ["-h"] => {
            print!("{}", usage_text());
            ExitCode::SUCCESS
        }
        // `--version` prints the Cargo.toml workspace version and exits 0 —
        // not the usage block with exit 1 (the unknown-command path).
        ["--version"] | ["-V"] => {
            println!("i8080 {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["cpm", path] => run_cpm_file(path, i8080_core::CpuKind::I8080),
        // `cpm [--cpu 8080|z80] <file.com>` (Z80 plan M1): the flag picks
        // the core; an unknown value is a one-line error naming both values
        // and exit 1 — checked before the file, so `cpm --cpu ppc README.md`
        // says what is wrong with the flag, not the file.
        ["cpm", "--cpu", kind, path] => match *kind {
            "8080" => run_cpm_file(path, i8080_core::CpuKind::I8080),
            "z80" => run_cpm_file(path, i8080_core::CpuKind::Z80),
            other => {
                eprintln!("i8080: cpm: --cpu wants 8080 or z80, got '{other}'");
                ExitCode::FAILURE
            }
        },
        // `mkdisk [--force] [--hd] <img>`: write the CP/M 2.2 system disk
        // image; `--hd` writes the 4 MB z80pack hard-disk image instead (M4a).
        // Without --force an existing image is a one-line error, exit 1 —
        // the image is never overwritten by accident.
        ["mkdisk", rest @ ..] => run_mkdisk(rest),
        // `disk put <img> <file>...`: store host files in a CP/M image (M5),
        // so they run from the A> prompt.
        ["disk", rest @ ..] => run_disk(rest),
        // `boot [--cpu 8080|z80] [--headless --keys keys.txt --until 'A>']
        // <img> [b.img]`: boot the real CP/M 2.2 (M4) — a terminal session,
        // or the headless proof that prints the console output.
        ["boot", rest @ ..] => run_boot(rest),
        // `basic [--headless --keys keys.txt] [work.img]` (M2a): BBC BASIC
        // (Z80) at once — the embedded unmodified BBCBASIC.COM on the Z80
        // core with no CP/M prompt first; *BYE (OSCLI) is the exit-to-CP/M
        // command — bare `BYE` answers "Mistake" in the unmodified COM.
        ["basic", rest @ ..] => run_basic(rest),
        // Bare `cpm` is the edges rung's missing-argument case: exactly one
        // line on stderr, exit 1 — not the 4-line usage block (usage stays
        // available via --help and bare i8080).
        ["cpm"] => {
            eprintln!("i8080: cpm: missing file argument (see i8080 --help)");
            ExitCode::FAILURE
        }
        ["asm", rest @ ..] => run_asm(rest),
        ["play", rest @ ..] => run_play(rest),
        ["spectrum", rest @ ..] => run_spectrum(rest),
        // `games`: the full-screen game list — the bare `i8080` entry point
        // before the bare path became CP/M-at-once.
        ["games"] => {
            if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
                tui_session(None, i8080_core::CpuKind::I8080, false)
            } else {
                eprintln!("i8080: games: the game list needs a terminal (see i8080 --help)");
                ExitCode::FAILURE
            }
        }
        _ => usage(),
    }
}

/// The usage block as text: printed on stdout for `--help` (exit 0) and on
/// stderr for the no-argument / unknown-command paths (exit 1). It tells the
/// truth about what works — `cpm`, `asm` and `play` are all real commands.
fn usage_text() -> String {
    let mut s = String::new();
    s.push_str("usage: i8080 <command>\n");
    s.push_str("  cpm [--cpu 8080|z80] <file.com>  run a CP/M program (default 8080)\n");
    s.push_str(
        "  mkdisk [--force] [--hd] <img>  write a CP/M 2.2 system disk image; --hd: the 4 MB one\n",
    );
    s.push_str("  disk put <img> <file>...      store host files in a CP/M disk image\n");
    s.push_str("  disk get <img> <file> [-o out]  extract a file from a CP/M disk image (the output path may also be positional)\n");
    s.push_str("  disk ls <img>                list the files of a CP/M disk image\n");
    s.push_str("  boot [--cpu 8080|z80] [--headless --keys keys.txt --until 'A>'] [--trace-keys] <img> [b.img]\n");
    s.push_str("             boot a CP/M 2.2 disk image and work at its A> prompt\n");
    s.push_str("  basic [--headless --keys keys.txt] [work.img]\n");
    // The unmodified ROM answers bare `BYE` with "Mistake" (it is not a
    // keyword); the exit is the OSCLI `*BYE`, and Ctrl-] always works.
    s.push_str("             run BBC BASIC (Z80) at once; *BYE leaves the emulator back at your shell (Ctrl-] quits from anywhere)\n");
    s.push_str("  asm <file.asm> -o <out.bin>  assemble 8080 source\n");
    s.push_str("  play [--cpu 8080|z80] [--graphics] <game.bin>  play a game (Space\n");
    s.push_str("             Invaders machine; --graphics draws real pixels: kitty\n");
    s.push_str("             protocol on kitty, sixel on xterm -six/foot/tmux)\n");
    s.push_str("             --headless --frames N --screenshot out.png [--keys keys.txt]:\n");
    s.push_str(
        "             run N frames with scripted key events and write the picture, no terminal\n",
    );
    s.push_str(
        "  spectrum [--graphics] [--headless --frames N --screenshot out.png] [--keys keys.txt]\n",
    );
    s.push_str("             switch on the ZX Spectrum 48K (the embedded ROM): a terminal\n");
    s.push_str("             session by default (Ctrl-] quits; --graphics draws real pixels,\n");
    s.push_str(
        "             kitty protocol on kitty, sixel elsewhere); --headless runs N frames\n",
    );
    s.push_str("             and writes the 352x288 picture (256x192 screen + border)\n");
    // A person who reads --help first must learn what the bare command does
    // (CP/M at once) and that the games are one command away (`games`).
    s.push_str("\nno arguments [--cpu 8080|z80]: boot CP/M at once (cpm.img in the current directory, created on first run);\n");
    s.push_str(
        "games:         open the full-screen game list (interactive; arrows choose, Enter plays)\n",
    );
    s.push_str(
        "game keys:   C coin  1 start  ←/→ or A/D move  Space fire  P pause  Esc back/quit\n",
    );
    s
}

/// Print the usage block on stderr and exit 1 (the no-arguments / unknown-
/// command contract).
fn usage() -> ExitCode {
    eprint!("{}", usage_text());
    ExitCode::FAILURE
}

/// `mkdisk [--force] [--hd] <img>`: write the system disk image — the 8"
/// IBM 3740 one by default, the 4 MB z80pack-hd one with `--hd` (M4a).
/// Every failure path is a single line on stderr and exit 1; success is
/// silent. The flags may come in any order; a second image argument is a
/// one-line error.
fn run_mkdisk(args: &[&str]) -> ExitCode {
    let mut force = false;
    let mut hd = false;
    let mut path: Option<&str> = None;
    for arg in args {
        match *arg {
            "--force" => force = true,
            "--hd" => hd = true,
            other => {
                if path.is_some() {
                    eprintln!("i8080: mkdisk: unexpected argument '{other}' (see i8080 --help)");
                    return ExitCode::FAILURE;
                }
                path = Some(other);
            }
        }
    }
    let Some(path) = path else {
        eprintln!("i8080: mkdisk: missing image argument (see i8080 --help)");
        return ExitCode::FAILURE;
    };
    let path = std::path::Path::new(path);
    let result = if hd {
        i8080_cli::mkdisk::mkdisk_hd_file(path, force)
    } else {
        i8080_cli::mkdisk::mkdisk_file(path, force)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// `disk put <img> <file>...` / `disk get <img> <file> [-o out]` /
/// `disk ls <img>`: move and list files between the host and a CP/M image
/// (M5/M6/M8). Every failure path is a single line on stderr and exit 1;
/// success is silent (ls prints its list on stdout).
fn run_disk(args: &[&str]) -> ExitCode {
    match args {
        ["put", img, files @ ..] if !files.is_empty() => {
            let paths: Vec<&std::path::Path> = files.iter().map(std::path::Path::new).collect();
            match i8080_cli::disk::put_files(std::path::Path::new(img), &paths) {
                Ok(()) => ExitCode::SUCCESS,
                Err(why) => {
                    eprintln!("{why}");
                    ExitCode::FAILURE
                }
            }
        }
        ["get", img, file, "-o", out] => run_disk_get(img, file, Some(out)),
        ["get", img, file, out] => run_disk_get(img, file, Some(out)),
        ["get", img, file] => run_disk_get(img, file, None),
        // `disk ls <img>`: list the image's files without booting (M8).
        ["ls", img] => run_disk_ls(img),
        _ => {
            eprintln!("i8080: disk: expected 'ls <img>', 'put <img> <file>...' or 'get <img> <file> [-o out]' (see i8080 --help)");
            ExitCode::FAILURE
        }
    }
}

/// `disk ls <img>`: list the files of a CP/M image, one NAME.TYPE per line
/// (M8). Every failure path is a single line on stderr and exit 1.
fn run_disk_ls(img: &str) -> ExitCode {
    match i8080_cli::disk::list_files(std::path::Path::new(img)) {
        Ok(files) => {
            let stdout = std::io::stdout();
            let mut out = stdout.lock();
            for f in &files {
                if writeln!(out, "{f}").is_err() {
                    eprintln!("i8080: disk ls: write error");
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// `disk get <img> <file> [-o out]`: extract one file from a CP/M image (M6).
fn run_disk_get(img: &str, file: &str, out: Option<&str>) -> ExitCode {
    let out = out.map(std::path::Path::new);
    match i8080_cli::disk::get_file(std::path::Path::new(img), std::path::Path::new(file), out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// `boot`: run the real CP/M 2.2 from a disk image (M4). Terminal session by
/// default (Ctrl-] quits, the terminal is left exactly as it was); `--headless`
/// prints the console output instead, with GOAL outcome 7's keys file and the
/// `--until` stop string — `--until` optional: without it the run plays the
/// whole keys file and ends at the prompt (exit 0). Every failure path is one
/// line on stderr, exit 1.
/// The bare-terminal entry: the usage block without a terminal, the CP/M
/// session with one.
fn bare_entry(kind: i8080_core::CpuKind) -> ExitCode {
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        run_bare_boot(kind)
    } else {
        usage()
    }
}

/// The bare-terminal path: CP/M at once on `kind` — `cpm.img` in the current
/// directory, written on first run with the mkdisk system image (an existing
/// image is never overwritten: it is only created when missing), then the
/// same session `boot --cpu <kind> cpm.img` runs. The 8080 is the default
/// core, as everywhere else.
fn run_bare_boot(kind: i8080_core::CpuKind) -> ExitCode {
    let path = std::path::Path::new("cpm.img");
    if !path.exists() {
        if let Err(e) = std::fs::write(path, i8080_cli::mkdisk::build_image()) {
            eprintln!("i8080: cpm.img: cannot write: {e}");
            return ExitCode::FAILURE;
        }
    }
    match kind {
        i8080_core::CpuKind::I8080 => run_boot(&["cpm.img"]),
        i8080_core::CpuKind::Z80 => run_boot(&["--cpu", "z80", "cpm.img"]),
    }
}

fn run_boot(args: &[&str]) -> ExitCode {
    let mut headless = false;
    let mut keys: Option<&str> = None;
    let mut until: Option<&str> = None;
    let mut trace_keys = false;
    // M11: `boot --cpu 8080|z80` — the same contract as `cpm --cpu` (an
    // unknown value is a one-line error naming both values, exit 1, before
    // the image checks).
    let mut kind = i8080_core::CpuKind::I8080;
    let mut pos: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--headless" => {
                headless = true;
                i += 1;
            }
            "--trace-keys" => {
                trace_keys = true;
                i += 1;
            }
            "--cpu" => {
                if i + 1 >= args.len() {
                    eprintln!("i8080: boot: --cpu needs a value (see i8080 --help)");
                    return ExitCode::FAILURE;
                }
                match args[i + 1] {
                    "8080" => kind = i8080_core::CpuKind::I8080,
                    "z80" => kind = i8080_core::CpuKind::Z80,
                    other => {
                        eprintln!("i8080: boot: --cpu wants 8080 or z80, got '{other}'");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--keys" | "--until" => {
                let flag = args[i];
                if i + 1 >= args.len() {
                    eprintln!("i8080: boot: {flag} needs a value (see i8080 --help)");
                    return ExitCode::FAILURE;
                }
                match flag {
                    "--keys" => keys = Some(args[i + 1]),
                    _ => until = Some(args[i + 1]),
                }
                i += 2;
            }
            other => {
                pos.push(other);
                i += 1;
            }
        }
    }
    let (image, second) = match pos.as_slice() {
        [a] => (*a, None),
        [a, b] => (*a, Some(*b)),
        [] => {
            eprintln!("i8080: boot: missing image argument (see i8080 --help)");
            return ExitCode::FAILURE;
        }
        _ => {
            eprintln!("i8080: boot: expected one or two images (see i8080 --help)");
            return ExitCode::FAILURE;
        }
    };
    let mut machine = match i8080_cli::boot::BootMachine::new_with_kind(
        std::path::Path::new(image),
        second.map(std::path::Path::new),
        kind,
    ) {
        Ok(m) => m,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    // The sign-on: one line, `64K CP/M 2.2` plus the emulator's version
    // (GOAL outcome 3), ended CR LF like every CP/M output line.
    let signon = format!("64K CP/M 2.2 i8080 {}\r\n", env!("CARGO_PKG_VERSION"));
    if headless {
        let keys = match keys {
            Some(k) => match i8080_cli::boot::parse_keys_file(std::path::Path::new(k)) {
                Ok(k) => k,
                Err(why) => {
                    eprintln!("{why}");
                    return ExitCode::FAILURE;
                }
            },
            None => Vec::new(),
        };
        let stdout = std::io::stdout();
        let mut sink = stdout.lock();
        if sink.write_all(signon.as_bytes()).is_err() {
            eprintln!("i8080: boot: write error");
            return ExitCode::FAILURE;
        }
        if trace_keys {
            // The ticket's trace flag: every incoming keyboard byte (here:
            // each keys-file event) logged in hex on stderr, never stdout.
            for (_, bytes) in &keys {
                eprintln!("i8080: key: {}", hex_bytes(bytes));
            }
        }
        match i8080_cli::boot::run_headless(&mut machine, until, &keys, &mut sink) {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        }
    } else {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            eprintln!(
                "i8080: boot: {image}: booting needs a terminal (see i8080 --help for --headless)"
            );
            return ExitCode::FAILURE;
        }
        boot_tty(&mut machine, &signon, trace_keys)
    }
}

/// `basic`: BBC BASIC (Z80) at once (M2a) — the embedded unmodified
/// BBCBASIC.COM loaded at 0100h on the Z80 core, with a blank CP/M system
/// in memory (no image) or the given image; no CP/M prompt first. The
/// headless run plays the keys file and ends when the keys are exhausted
/// (the guest's console-status polling counts toward `blocked`) or at the
/// guest's warm boot (`*BYE` — T4: the emulator leaves back at the shell);
/// the terminal session is the boot tty driver (Ctrl-] quits, Ctrl-C
/// warm-boots — which also ends the session). Every failure path is one
/// line on stderr, exit 1.
fn run_basic(args: &[&str]) -> ExitCode {
    let mut headless = false;
    let mut keys: Option<&str> = None;
    let mut trace_keys = false;
    let mut pos: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--headless" => {
                headless = true;
                i += 1;
            }
            "--trace-keys" => {
                trace_keys = true;
                i += 1;
            }
            "--keys" => {
                if i + 1 >= args.len() {
                    eprintln!("i8080: basic: --keys needs a value (see i8080 --help)");
                    return ExitCode::FAILURE;
                }
                keys = Some(args[i + 1]);
                i += 2;
            }
            other => {
                pos.push(other);
                i += 1;
            }
        }
    }
    let image = match pos.as_slice() {
        [] => None,
        [a] => Some(std::path::Path::new(a)),
        _ => {
            eprintln!("i8080: basic: expected at most one image (see i8080 --help)");
            return ExitCode::FAILURE;
        }
    };
    let mut machine = match i8080_cli::basic::machine(image) {
        Ok(m) => m,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    // GOAL outcome 3 / ACCEPTANCE M3: without an image BASIC runs on a
    // blank in-memory disk — the ONE line before the sign-on says saved
    // programs are lost on exit (host-side, stdout, in both modes: the tty
    // path rides boot_tty's sign-on slot so it lands after the screen
    // clear, ahead of the guest's sign-on).
    const NO_IMAGE_WARNING: &str =
        "i8080: basic: no disk image — programs you SAVE are lost on exit";
    if headless {
        let keys = match keys {
            Some(k) => match i8080_cli::boot::parse_keys_file(std::path::Path::new(k)) {
                Ok(k) => k,
                Err(why) => {
                    eprintln!("{why}");
                    return ExitCode::FAILURE;
                }
            },
            None => Vec::new(),
        };
        if trace_keys {
            for (_, bytes) in &keys {
                eprintln!("i8080: key: {}", hex_bytes(bytes));
            }
        }
        let stdout = std::io::stdout();
        let mut sink = stdout.lock();
        if image.is_none() {
            let _ = writeln!(sink, "{NO_IMAGE_WARNING}");
        }
        match i8080_cli::boot::run_headless(&mut machine, None, &keys, &mut sink) {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        }
    } else {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            eprintln!(
                "i8080: basic: a terminal session needs a terminal (see i8080 --help for --headless)"
            );
            return ExitCode::FAILURE;
        }
        let signon = if image.is_none() {
            // raw mode: `\n` alone keeps the column — the boot sign-on's
            // `\r\n` (line 303) is the terminal's own convention.
            format!("{NO_IMAGE_WARNING}\r\n")
        } else {
            String::new()
        };
        boot_tty(&mut machine, &signon, trace_keys)
    }
}

/// The trace flag's hex rendering: space-separated lowercase byte pairs.
fn hex_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The terminal session (M4): raw mode, no alternate screen — this is a
/// console, not a game. The session owns the screen: on entry the terminal
/// is cleared and the cursor homed (ESC[2J ESC[H) so the sign-on starts at
/// row 1 with no old text above it. Ctrl-] quits from anywhere and the
/// terminal is left exactly as it was: cursor visible, echo on, prompt on a
/// clean line.
fn boot_tty(
    machine: &mut i8080_cli::boot::BootMachine,
    signon: &str,
    trace_keys: bool,
) -> ExitCode {
    let mut out = std::io::stdout();
    if enable_raw_mode().is_err() {
        eprintln!("i8080: boot: cannot initialize the terminal");
        return ExitCode::FAILURE;
    }
    // Own the screen: clear + home before the sign-on, so it lands on row 1.
    if out.write_all(b"\x1b[2J\x1b[H").is_err() {
        let _ = disable_raw_mode();
        eprintln!("i8080: boot: terminal write error");
        return ExitCode::FAILURE;
    }
    if out
        .write_all(signon.as_bytes())
        .and_then(|()| out.flush())
        .is_err()
    {
        let _ = disable_raw_mode();
        eprintln!("i8080: boot: terminal write error");
        return ExitCode::FAILURE;
    }
    let mut ok = true;
    // Steps between event polls. Polling crossterm once per instruction costs
    // a syscall each and starves the guest (measured: ~1.2M instr/s vs ~100M
    // headless — ZEXDOC crawled for minutes per group); the batch keeps the
    // poll overhead under a percent while the quit key and typed input stay
    // responsive (the tty driver buffers them).
    const STEP_BATCH: u64 = 8192;
    loop {
        let mut budget_hit = false;
        for _ in 0..STEP_BATCH {
            if machine.step().is_err() {
                budget_hit = true;
                break;
            }
            if machine.bus.blocked || machine.bus.quit {
                break; // the guest waits at its prompt (or its warm boot ended the session, T4) — go read a key / leave
            }
        }
        if budget_hit {
            break;
        }
        while event::poll(Duration::ZERO).unwrap_or(false) {
            if let Ok(Event::Key(k)) = event::read() {
                if is_quit_key(&k) {
                    machine.bus.quit = true;
                    break;
                }
                if let Some(bytes) = boot_key(&k) {
                    if trace_keys {
                        eprintln!("i8080: key: {}", hex_bytes(&bytes));
                    }
                    machine.bus.push_input(&bytes);
                    machine.note_activity();
                }
            }
        }
        let data = machine.bus.take_output();
        if !data.is_empty() && out.write_all(&data).and_then(|()| out.flush()).is_err() {
            ok = false;
            break;
        }
        if machine.bus.quit {
            // Ctrl-] or the guest's warm boot ending the session (T4: `*BYE`
            // leaves back at the shell) — leave; the terminal is restored below.
            break;
        }
        // The drain above may have fed the guest while it sat blocked: with
        // bytes buffered the guest has not re-idled since, so `blocked` is
        // stale — the next batch runs what is already in the bus. Parking on
        // the key read with input pending would freeze the guest on its own
        // keys (the burst-park defect: one burst echoed only its first
        // character and the command never ran until the next key arrived).
        if machine.bus.blocked && !machine.bus.input_is_empty() {
            machine.bus.blocked = false;
        }
        if machine.bus.blocked {
            machine.bus.blocked = false;
            // Block on the next key: the guest is waiting at its prompt.
            let key = loop {
                match event::read() {
                    Ok(Event::Key(k)) => break Some(k),
                    Ok(_) => continue,
                    Err(_) => break None,
                }
            };
            match key {
                Some(k) if is_quit_key(&k) => machine.bus.quit = true,
                Some(k) => {
                    if let Some(bytes) = boot_key(&k) {
                        if trace_keys {
                            eprintln!("i8080: key: {}", hex_bytes(&bytes));
                        }
                        machine.bus.push_input(&bytes);
                        machine.note_activity();
                    }
                }
                None => {
                    ok = false;
                    break;
                }
            }
        }
    }
    // Leave the terminal exactly as it was found: a clean line, the cursor
    // visible, echo back on (raw mode restores the saved termios).
    let _ = out.write_all(b"\r\n");
    let _ = out.flush();
    let _ = execute!(out, cursor::Show);
    let _ = disable_raw_mode();
    if ok {
        ExitCode::SUCCESS
    } else {
        eprintln!("i8080: boot: terminal write error");
        ExitCode::FAILURE
    }
}

/// Ctrl-] — the emulator's quit key (CP/M itself uses every other control
/// key, GOAL). crossterm 0.29 reports the byte 0x1D as Char('5') with the
/// control modifier (its 0x1C..=0x1F -> '4'..='7' mapping); accept the
/// literal Char(']') form too.
fn is_quit_key(k: &KeyEvent) -> bool {
    if !k
        .modifiers
        .contains(crossterm::event::KeyModifiers::CONTROL)
    {
        return false;
    }
    matches!(k.code, KeyCode::Char(']') | KeyCode::Char('5'))
}

/// A terminal key to the bytes CP/M sees: Enter is CR, Backspace (the host
/// sends DEL in raw mode) is Ctrl-H so it erases visibly, control letters
/// pass through masked, printable text as typed (GOAL conventions). Anything
/// else (arrows, function keys) is ignored; Ctrl-] never reaches here.
fn boot_key(k: &KeyEvent) -> Option<Vec<u8>> {
    if !is_press(k) {
        return None;
    }
    if is_quit_key(k) {
        return None;
    }
    match k.code {
        KeyCode::Enter => Some(vec![0x0D]),
        KeyCode::Backspace => Some(vec![0x08]),
        KeyCode::Char(c) => {
            if k.modifiers
                .contains(crossterm::event::KeyModifiers::CONTROL)
            {
                Some(vec![(c as u32 & 0x1F) as u8])
            } else {
                let mut b = [0u8; 4];
                Some(c.encode_utf8(&mut b).as_bytes().to_vec())
            }
        }
        KeyCode::Esc => Some(vec![0x1B]),
        _ => None,
    }
}

/// `cpm <file.com>`: run one CP/M program. Every failure path is a single
/// line on stderr and exit 1; a successful run streams the program's BDOS
/// console output to stdout as it is produced — banner first, each line as
/// it completes — and exits 0.
fn run_cpm_file(path: &str, kind: i8080_core::CpuKind) -> ExitCode {
    // A directory is a real path a user points at (the README names
    // `fixtures/` constantly), so it gets an error that names the real
    // problem — `is a directory` — instead of one that blames the file name.
    // Checked before the extension test, so even a directory named
    // `thing.com` says so.
    if std::fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false) {
        return one_line_error(path, "is a directory");
    }
    // A .COM program is identified by its extension: anything else (a wrong
    // extension, no extension, or a garbage file like README.md) is not a
    // program to run, so it gets GOAL.md's invalid-file treatment — a
    // one-line error and exit 1 — instead of being executed. Any byte
    // sequence is valid 8080 code, so the extension is the only sound
    // discriminator; garbage under a .COM name still runs.
    let is_com = std::path::Path::new(path)
        .extension()
        .map(|ext| ext.eq_ignore_ascii_case("com"))
        .unwrap_or(false);
    if !is_com {
        return one_line_error(path, "not a .COM program (wrong file extension)");
    }
    let code = match std::fs::read(path) {
        Ok(code) => code,
        Err(err) => return one_line_error(path, &format!("cannot read: {err}")),
    };
    if code.is_empty() {
        return one_line_error(path, "file is empty");
    }
    // A .COM loads at 0100h; anything bigger would overflow the 64K image
    // (and trip CpmBus::load's assert), so reject it here instead.
    if code.len() > 0xFF00 {
        return one_line_error(path, "file is too large to load at 0100h");
    }
    let mut bus = i8080_core::CpmBus::default();
    bus.load(&code);
    // Stream the console output as it is produced (fix item: a ~30s ZEXDOC
    // run used to show nothing until the very end, so a first-time user
    // could not tell a working run from a hang). stdout is the sink;
    // `bus.out` still collects the full transcript for the end-of-run
    // checks below. Sink write errors are ignored by design — a broken
    // stdout is the shell's problem, the run is the product.
    bus.set_sink(Box::new(std::io::stdout()));
    let mut cpu = i8080_core::Cpu::with_kind(kind);
    i8080_core::run_cpm(&mut cpu, &mut bus);
    // End the run on a line boundary: a program whose console output does
    // not end in a newline (TST8080 finishes with `CPU IS OPERATIONAL` and
    // none) would leave the shell prompt concatenated with its last line,
    // so the runner appends the one missing newline — never a second one,
    // and never one for a program that printed nothing (stdout stays empty
    // and the no-output note still fires).
    if !bus.out.is_empty() && bus.out.last() != Some(&b'\n') {
        let mut out = std::io::stdout();
        if let Err(err) = out.write_all(b"\n") {
            return one_line_error(path, &format!("write error: {err}"));
        }
    }
    if bus.out.is_empty() {
        // The program ran to completion, so this is not a failure (exit 0);
        // but a silent exit looks like the runner did nothing, so say
        // plainly that the program ran and printed nothing. This is the
        // valid-.COM case (a non-.COM file never gets here); stderr, so
        // stdout stays pure program output.
        eprintln!("i8080: cpm: {path}: ran but produced no console output");
    }
    ExitCode::SUCCESS
}

/// The one-line error every `cpm` failure shares: `i8080: cpm: <path>: <why>`,
/// on stderr, exit 1.
fn one_line_error(path: &str, why: &str) -> ExitCode {
    eprintln!("i8080: cpm: {path}: {why}");
    ExitCode::FAILURE
}

/// `asm <file.asm> -o <out.bin>`: assemble 8080 source (Intel mnemonics)
/// into a binary at 0100h. Every failure path is a single line on stderr
/// and exit 1 — never a panic; success writes the bytes and exits 0. (M8
/// refines the error wording; M7 only needs the happy path plus honest
/// one-line errors.)
fn run_asm(args: &[&str]) -> ExitCode {
    // Parse: one input file plus `-o <out>`.
    let mut input: Option<&str> = None;
    let mut output: Option<&str> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "-o" | "--output" => {
                if i + 1 >= args.len() {
                    return one_line_asm_error("missing output file after -o");
                }
                output = Some(args[i + 1]);
                i += 2;
            }
            other => {
                if input.is_some() {
                    return one_line_asm_error(&format!("unexpected argument '{other}'"));
                }
                input = Some(other);
                i += 1;
            }
        }
    }
    let (Some(input), Some(output)) = (input, output) else {
        return one_line_asm_error("usage: i8080 asm <file.asm> -o <out.bin>");
    };
    let source = match std::fs::read_to_string(input) {
        Ok(source) => source,
        Err(err) => {
            return one_line_asm_error(&format!("cannot read {input}: {err}"));
        }
    };
    // A .COM assembles at 0100h; the source's own ORG directive (if any)
    // overrides this, and TST8080.ASM carries `ORG 00100H`.
    let bytes = match i8080_asm::assemble(&source, 0x0100) {
        Ok(bytes) => bytes,
        Err(e) => {
            return one_line_asm_error(&format!("{input}: line {}: {}", e.line, e.msg));
        }
    };
    if let Err(err) = std::fs::write(output, &bytes) {
        return one_line_asm_error(&format!("cannot write {output}: {err}"));
    }
    ExitCode::SUCCESS
}

/// The one-line error every `asm` failure shares: `i8080: asm: <why>`, on
/// stderr, exit 1.
fn one_line_asm_error(why: &str) -> ExitCode {
    eprintln!("i8080: asm: {why}");
    ExitCode::FAILURE
}

// ---- M10: the game plays in a real terminal -------------------------------

/// The status line under the picture: the controls, always the same width so
/// the picture above it never jitters. checks/m10.sh greps it.
const STATUS: &str = "C coin  1 start  ←/→ or A/D move  Space fire  P pause  Esc back/quit";

/// One machine pulse per key press: a tap is one short step (the port-1
/// pulse is consumed by the game's next IN 1) and a hold keeps re-pulsing
/// through the terminal's key repeat. GOAL.md's port-1 bit layout.
fn key_bits(k: &KeyEvent) -> u8 {
    match k.code {
        KeyCode::Char('c') | KeyCode::Char('C') => 0x01, // coin
        KeyCode::Char('1') => 0x04,                      // 1P start
        KeyCode::Char('2') => 0x02,                      // 2P start
        KeyCode::Left | KeyCode::Char('a') | KeyCode::Char('A') => 0x20,
        KeyCode::Right | KeyCode::Char('d') | KeyCode::Char('D') => 0x40,
        KeyCode::Char(' ') => 0x10, // fire
        _ => 0,
    }
}

/// Unix terminals report key presses (and repeats while held); release
/// events would double-fire toggles, so only press/repeat act.
fn is_press(k: &KeyEvent) -> bool {
    matches!(k.kind, KeyEventKind::Press | KeyEventKind::Repeat)
}

/// `play`: one game on the Space Invaders machine. Two modes: the terminal
/// game (one bare `<game.bin>` argument, M10) and the headless proof
/// (`--headless --frames N --screenshot out.png [--keys keys.txt]`, M12,
/// GOAL.md success 7). Everything that is not "a readable game image and
/// what the mode needs" is a one-line error and exit 1.
fn run_play(args: &[&str]) -> ExitCode {
    let mut headless = false;
    let mut frames: Option<u64> = None;
    let mut screenshot: Option<&str> = None;
    let mut keys: Option<&str> = None;
    let mut kind = i8080_core::CpuKind::I8080;
    let mut graphics = false;
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--headless" => {
                headless = true;
                i += 1;
            }
            // `--graphics`: draw the picture as real pixels instead of
            // braille (kitty protocol on kitty, sixel elsewhere; TERM picks).
            "--graphics" => {
                graphics = true;
                i += 1;
            }
            // `--cpu 8080|z80` (the same contract as `cpm --cpu`: an unknown
            // value is a one-line error naming both values, exit 1).
            "--cpu" => {
                if i + 1 >= args.len() {
                    eprintln!("i8080: play: --cpu needs a value (see i8080 --help)");
                    return ExitCode::FAILURE;
                }
                match args[i + 1] {
                    "8080" => kind = i8080_core::CpuKind::I8080,
                    "z80" => kind = i8080_core::CpuKind::Z80,
                    other => {
                        eprintln!("i8080: play: --cpu wants 8080 or z80, got '{other}'");
                        return ExitCode::FAILURE;
                    }
                }
                i += 2;
            }
            "--frames" | "--screenshot" | "--keys" => {
                let flag = args[i];
                if i + 1 >= args.len() {
                    eprintln!("i8080: play: {flag} needs a value (see i8080 --help)");
                    return ExitCode::FAILURE;
                }
                match flag {
                    "--frames" => match args[i + 1].parse::<u64>() {
                        Ok(n) => frames = Some(n),
                        Err(_) => {
                            eprintln!(
                                "i8080: play: --frames needs a number, got '{}'",
                                args[i + 1]
                            );
                            return ExitCode::FAILURE;
                        }
                    },
                    "--screenshot" => screenshot = Some(args[i + 1]),
                    _ => keys = Some(args[i + 1]),
                }
                i += 2;
            }
            other => {
                positional.push(other);
                i += 1;
            }
        }
    }
    if graphics && headless {
        eprintln!("i8080: play: --graphics is a terminal option (see i8080 --help)");
        return ExitCode::FAILURE;
    }
    if headless {
        return run_play_headless(frames, screenshot, keys, &positional, kind);
    }
    let path = match positional.as_slice() {
        [] => {
            eprintln!("i8080: play: missing game file (see i8080 --help)");
            return ExitCode::FAILURE;
        }
        [p] => *p,
        _ => {
            eprintln!("i8080: play: expected one game file (see i8080 --help)");
            return ExitCode::FAILURE;
        }
    };
    let rom = match read_rom(path) {
        Ok(rom) => rom,
        Err(code) => return code,
    };
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        eprintln!(
            "i8080: play: {path}: playing needs a terminal (see i8080 --help for --headless)"
        );
        return ExitCode::FAILURE;
    }
    tui_session(Some(rom), kind, graphics)
}

/// The headless mode (GOAL.md success 7 / M12): `--headless` requires
/// `--frames N` and `--screenshot out.png`; `--keys keys.txt` is optional.
/// Runs the machine frames with the scripted key events and writes the final
/// 224x256 picture — no terminal involved.
fn run_play_headless(
    frames: Option<u64>,
    screenshot: Option<&str>,
    keys: Option<&str>,
    positional: &[&str],
    kind: i8080_core::CpuKind,
) -> ExitCode {
    let (Some(frames), Some(screenshot)) = (frames, screenshot) else {
        eprintln!(
            "i8080: play: --headless needs --frames N and --screenshot out.png (see i8080 --help)"
        );
        return ExitCode::FAILURE;
    };
    let path = match positional {
        [p] => *p,
        [] => {
            eprintln!("i8080: play: missing game file (see i8080 --help)");
            return ExitCode::FAILURE;
        }
        _ => {
            eprintln!("i8080: play: expected one game file (see i8080 --help)");
            return ExitCode::FAILURE;
        }
    };
    let rom = match read_rom(path) {
        Ok(rom) => rom,
        Err(code) => return code,
    };
    match i8080_cli::run_headless(
        &rom,
        frames,
        std::path::Path::new(screenshot),
        keys.map(std::path::Path::new),
        kind,
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("i8080: play: {why}");
            ExitCode::FAILURE
        }
    }
}

/// `i8080 spectrum` (M1 — the machine switches on; M2 — the session): the
/// ZX Spectrum 48K on the embedded ROM. A bare run is the interactive
/// terminal session (raw mode, coloured text, Ctrl-] quits); `--headless
/// --frames N --screenshot out.png [--keys keys.txt]` is the scripted proof.
/// A file argument feeds the tape in either mode (GOAL "How a person uses
/// it"). Everything that is not one of those is a one-line error and exit 1.
fn run_spectrum(args: &[&str]) -> ExitCode {
    let mut headless = false;
    let mut graphics = false;
    let mut frames: Option<u64> = None;
    let mut screenshot: Option<&str> = None;
    let mut keys: Option<&str> = None;
    let mut positional: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--headless" => {
                headless = true;
                i += 1;
            }
            // `--graphics`: draw the picture as real pixels (kitty protocol
            // on kitty, sixel elsewhere; TERM picks) instead of text blocks.
            "--graphics" => {
                graphics = true;
                i += 1;
            }
            "--frames" | "--screenshot" | "--keys" => {
                let flag = args[i];
                if i + 1 >= args.len() {
                    eprintln!("i8080: spectrum: {flag} needs a value (see i8080 --help)");
                    return ExitCode::FAILURE;
                }
                match flag {
                    "--frames" => match args[i + 1].parse::<u64>() {
                        Ok(n) => frames = Some(n),
                        Err(_) => {
                            eprintln!(
                                "i8080: spectrum: --frames needs a number, got '{}'",
                                args[i + 1]
                            );
                            return ExitCode::FAILURE;
                        }
                    },
                    "--screenshot" => screenshot = Some(args[i + 1]),
                    _ => keys = Some(args[i + 1]),
                }
                i += 2;
            }
            other => {
                positional.push(other);
                i += 1;
            }
        }
    }
    if graphics && headless {
        // The pixels need a terminal that speaks the protocol; the headless
        // proof writes its PNG.
        eprintln!("i8080: spectrum: --graphics is a terminal option (see i8080 --help)");
        return ExitCode::FAILURE;
    }
    if !headless {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            eprintln!(
                "i8080: spectrum: the session needs a terminal (see i8080 --help for --headless)"
            );
            return ExitCode::FAILURE;
        }
        // GOAL "How a person uses it": a file argument in the terminal feeds
        // the tape the way the headless run does; a `.sna`/`.z80` is the
        // snapshot boot (M5a) — the session starts the machine where it was
        // saved.
        let result = match positional.first().copied() {
            Some(tape) => i8080_cli::spectrum::run_tty_tape(
                i8080_cli::spectrum::SP48_ROM,
                std::path::Path::new(tape),
                graphics,
            ),
            None => i8080_cli::spectrum::run_tty(i8080_cli::spectrum::SP48_ROM, graphics),
        };
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(why) => {
                eprintln!("i8080: spectrum: {why}");
                ExitCode::FAILURE
            }
        };
    }
    let (Some(frames), Some(screenshot)) = (frames, screenshot) else {
        eprintln!(
            "i8080: spectrum: --headless needs --frames N and --screenshot out.png (see i8080 --help)"
        );
        return ExitCode::FAILURE;
    };
    // A positional argument is the tape: fed through EAR to the ROM's own
    // loader with boot autostart (M3a-2) — or, for a `.sna`/`.z80`, the
    // snapshot boot (M5a): the machine starts where it was saved. Without
    // one, the scripted-keys run.
    let result = match positional.first().copied() {
        Some(file) if i8080_cli::spectrum::is_snapshot_path(std::path::Path::new(file)) => {
            i8080_cli::spectrum::run_headless_snapshot(
                i8080_cli::spectrum::SP48_ROM,
                frames,
                std::path::Path::new(screenshot),
                keys.map(std::path::Path::new),
                std::path::Path::new(file),
            )
        }
        Some(tape) => i8080_cli::spectrum::run_headless_tape(
            i8080_cli::spectrum::SP48_ROM,
            frames,
            std::path::Path::new(screenshot),
            std::path::Path::new(tape),
            keys.map(std::path::Path::new),
        ),
        None => i8080_cli::spectrum::run_headless(
            i8080_cli::spectrum::SP48_ROM,
            frames,
            std::path::Path::new(screenshot),
            keys.map(std::path::Path::new),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("i8080: spectrum: {why}");
            ExitCode::FAILURE
        }
    }
}

/// Read a game image, rejecting a missing file and an oversized ROM with the
/// shared one-line errors.
fn read_rom(path: &str) -> Result<Vec<u8>, ExitCode> {
    let rom = match std::fs::read(path) {
        Ok(rom) => rom,
        Err(err) => {
            eprintln!("i8080: play: {path}: cannot read: {err}");
            return Err(ExitCode::FAILURE);
        }
    };
    if rom.len() > 0x2000 {
        eprintln!(
            "i8080: play: {path}: {} bytes — too large for the 8K ROM",
            rom.len()
        );
        return Err(ExitCode::FAILURE);
    }
    Ok(rom)
}

/// One terminal session: the game first when `play` started it (Esc hands
/// back to the list), then the game list (Esc or q quits). Raw mode and the
/// alternate screen wrap everything, and the terminal is always restored.
fn tui_session(game: Option<Vec<u8>>, kind: i8080_core::CpuKind, graphics: bool) -> ExitCode {
    let mut out = std::io::stdout();
    if enable_raw_mode().is_err() || execute!(out, EnterAlternateScreen, cursor::Hide).is_err() {
        let _ = disable_raw_mode();
        eprintln!("i8080: cannot initialize the terminal");
        return ExitCode::FAILURE;
    }
    let _ = out.write_all(b"\x1b[2J");
    let mut ok = true;
    if let Some(rom) = &game {
        if play_screen(&mut out, rom, kind, graphics).is_err() {
            ok = false;
        }
    }
    // A graphics frame paints pixels the list's text rows would otherwise
    // draw over: clear once before handing back (braille rows overdraw
    // themselves).
    if graphics && ok && out.write_all(b"\x1b[2J\x1b[H").is_err() {
        ok = false;
    }
    if ok && list_screen(&mut out).is_err() {
        ok = false;
    }
    let _ = execute!(out, cursor::Show, LeaveAlternateScreen);
    let _ = disable_raw_mode();
    if ok {
        ExitCode::SUCCESS
    } else {
        eprintln!("i8080: terminal write error");
        ExitCode::FAILURE
    }
}

/// The game screen: 60 fps — one machine frame (33,280 cycles, GOAL.md's
/// 1.9968 MHz / 60) of work, a full braille redraw and the status line.
/// Esc hands back to the game list.
fn play_screen(
    out: &mut std::io::Stdout,
    rom: &[u8],
    kind: i8080_core::CpuKind,
    graphics: bool,
) -> std::io::Result<()> {
    let mut machine = Machine::with_kind(rom, kind);
    let mut paused = false;
    let frame_time = Duration::from_nanos(1_000_000_000 / 60);
    let mut tick = Instant::now();
    loop {
        while event::poll(Duration::ZERO)? {
            if let Event::Key(k) = event::read()? {
                if !is_press(&k) {
                    continue;
                }
                match k.code {
                    KeyCode::Esc => return Ok(()),
                    KeyCode::Char('p') | KeyCode::Char('P') => paused = !paused,
                    _ => {
                        let bits = key_bits(&k);
                        if bits != 0 {
                            machine.bus.set_inputs(bits);
                        }
                    }
                }
            }
        }
        if !paused {
            machine.frame();
        }
        draw_game(out, &mut machine, paused, graphics)?;
        let elapsed = tick.elapsed();
        if elapsed < frame_time {
            std::thread::sleep(frame_time - elapsed);
        }
        tick = Instant::now();
    }
}

/// One full-frame redraw, fitted to the real terminal: every grid row
/// positioned absolutely (the picture never scrolls), each row the terminal's
/// width, then the status line on the last row. The 112x64 braille picture is
/// nearest-neighbour scaled to `cols x (rows - 1)` so the ship (grid rows
/// 55-57) and the whole picture stay visible on small terminals (GOAL "fills
/// the terminal, centred"). A terminal that reports no size (a bare 0x0 pty,
/// which is what the m10 checks drive against) keeps the fixed 112x65 grid —
/// there is nothing to fit to. With `--graphics` the picture goes out as real
/// pixels instead (graphics.rs); the status line is unchanged either way.
fn draw_game(
    out: &mut std::io::Stdout,
    machine: &mut Machine,
    paused: bool,
    graphics: bool,
) -> std::io::Result<()> {
    let grid = render_grid(&machine.bus);
    let (cols, rows) = match terminal_size() {
        Ok((c, r)) if c > 0 && r > 0 => (c, r),
        _ => (GRID_COLS as u16, (GRID_ROWS + 1) as u16),
    };
    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    if graphics {
        // Real pixels at the machine's aspect; the status line still owns the
        // last row below the picture. TERM picks the protocol: kitty speaks
        // its own, everything else sixel (is_kitty). Home first: the placement
        // anchors at the cursor, and after the status write that is the bottom
        // row — an image anchored there overflows and scrolls the screen.
        buf.extend_from_slice(b"\x1b[H");
        let frame = if i8080_cli::graphics::is_kitty() {
            i8080_cli::graphics::kitty_frame(&grid, cols, rows)
        } else {
            i8080_cli::graphics::sixel_frame(&grid, cols, rows)
        };
        buf.extend_from_slice(&frame);
    } else {
        let fitted = fit_grid(&grid, cols, rows);
        for (i, row) in fitted.iter().enumerate() {
            buf.extend_from_slice(format!("\x1b[{};1H", i + 1).as_bytes());
            for &c in row {
                let mut b = [0u8; 4];
                buf.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
            }
        }
    }
    if rows >= 1 {
        buf.extend_from_slice(format!("\x1b[{};1H", rows).as_bytes());
        // Mirror the machine's score and credits as ASCII ahead of the keys:
        // the picture's own HUD is braille-drawn and scales down with the
        // fit, so on a small terminal (100x40) no digit is otherwise readable
        // — a person could not tell whether hits land. Addresses are the game
        // source's EQU table (SCORE 202DH 16-bit, display capped at 9999;
        // CREDIT 2003H, a single digit); the status line is truncated to the
        // terminal width so it never wraps past the last column.
        let score = (machine.bus.read(0x202D) as u16) | ((machine.bus.read(0x202E) as u16) << 8);
        let credits = machine.bus.read(0x2003);
        let mut status = format!(
            "SCORE {:04}  CREDIT {}  {}",
            score.min(9999),
            credits,
            STATUS
        );
        if paused {
            status.push_str("  PAUSED");
        }
        let visible: String = status.chars().take(cols as usize).collect();
        buf.extend_from_slice(visible.as_bytes());
        let pad = (cols as usize).saturating_sub(visible.chars().count());
        buf.extend(std::iter::repeat_n(b' ', pad));
    }
    out.write_all(&buf)?;
    out.flush()
}

/// The bare-`i8080` game list: every games/*.bin with its title; Enter
/// plays, Esc or q quits. File names are shown as-is, so `invaders` is in
/// the capture for the later shell check.
fn list_screen(out: &mut std::io::Stdout) -> std::io::Result<()> {
    // Clear on entry: Esc hands the stale game frame (64 rows of braille plus
    // the status line on row 65) back to the list, and draw_list only writes
    // a few short rows — without this the list draws over the old picture.
    out.write_all(b"\x1b[2J\x1b[1;1H")?;
    let mut games: Vec<(String, Vec<u8>)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("games") {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("bin") {
                continue;
            }
            if let Ok(rom) = std::fs::read(&path) {
                let name = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                games.push((name, rom));
            }
        }
    }
    games.sort_by(|a, b| a.0.cmp(&b.0));
    let mut sel = 0usize;
    loop {
        while event::poll(Duration::ZERO)? {
            if let Event::Key(k) = event::read()? {
                if !is_press(&k) {
                    continue;
                }
                match k.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => return Ok(()),
                    KeyCode::Up => sel = sel.saturating_sub(1),
                    KeyCode::Down => {
                        if sel + 1 < games.len() {
                            sel += 1;
                        }
                    }
                    KeyCode::Enter => {
                        if let Some((_, rom)) = games.get(sel) {
                            // The list has no --cpu or --graphics of its own:
                            // games play on the default core (8080) in
                            // braille; pixels are the explicit `play --graphics`.
                            play_screen(out, rom, i8080_core::CpuKind::I8080, false)?;
                            // Esc hands back to this loop and draw_list only
                            // writes a few short rows — clear the stale game
                            // frame first or the list draws over the old
                            // picture (the entry clear above ran once, at
                            // startup, not after every play).
                            out.write_all(b"\x1b[2J\x1b[1;1H")?;
                        }
                    }
                    _ => {}
                }
            }
        }
        draw_list(out, &games, sel)?;
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The list screen: title, the navigation controls, the game keys (the same
/// STATUS line the in-game screen shows — GOAL's "one line on how to play",
/// so a person who never enters the game still learns C/1/←→/Space), and one
/// line per game (the selection marked with >). Redrawn every 50 ms — the
/// list is idle most of the time.
fn draw_list(
    out: &mut std::io::Stdout,
    games: &[(String, Vec<u8>)],
    sel: usize,
) -> std::io::Result<()> {
    let mut buf: Vec<u8> = Vec::new();
    let mut put = |row: usize, text: &str| {
        buf.extend_from_slice(format!("\x1b[{};1H", row + 1).as_bytes());
        buf.extend_from_slice(text.as_bytes());
    };
    put(1, "SPACE INVADERS — game list");
    put(3, "↑/↓ choose   Enter play   Esc or q quit");
    put(4, STATUS);
    if games.is_empty() {
        put(5, "no games built yet — run cargo build");
    }
    for (i, (name, _)) in games.iter().enumerate() {
        let mark = if i == sel { '>' } else { ' ' };
        let title = if name == "invaders" {
            "SPACE INVADERS"
        } else {
            "Press Enter to play"
        };
        put(5 + i, &format!("  {mark} {name}.bin   {title}"));
    }
    out.write_all(&buf)?;
    out.flush()
}
