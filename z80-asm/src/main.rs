use std::path::{Path, PathBuf};
use z80_asm::{assemble_detailed, Assembly};

fn usage() {
    println!(
        "usage: z80-asm [-o out.bin] [--map map.json] [--org address] [--version] [--help] <input.asm>"
    );
}

fn parse_num(s: &str) -> Result<u16, String> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(hex, 16).map_err(|_| format!("invalid address '{s}'"))
    } else {
        s.parse::<u16>()
            .map_err(|_| format!("invalid address '{s}'"))
    }
}

fn write_map(path: &Path, source: &Path, origin: u16, asm: &Assembly) -> std::io::Result<()> {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"origin\": {origin},\n"));
    out.push_str(&format!(
        "  \"source\": \"{}\",\n",
        source
            .display()
            .to_string()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    ));
    out.push_str("  \"symbols\": {\n");
    let symbols: Vec<_> = asm.symbols.iter().collect();
    for (i, (name, value)) in symbols.iter().enumerate() {
        let comma = if i + 1 == symbols.len() { "" } else { "," };
        out.push_str(&format!(
            "    \"{}\": {}{}\n",
            name.replace('\\', "\\\\").replace('"', "\\\""),
            value,
            comma
        ));
    }
    out.push_str("  },\n");
    out.push_str("  \"source_map\": [\n");
    for (i, entry) in asm.source_map.iter().enumerate() {
        let comma = if i + 1 == asm.source_map.len() {
            ""
        } else {
            ","
        };
        out.push_str(&format!(
            "    {{\"address\": {}, \"length\": {}, \"line\": {}, \"column\": {}}}{}\n",
            entry.address, entry.length, entry.line, entry.column, comma
        ));
    }
    out.push_str("  ]\n}\n");
    std::fs::write(path, out)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut map: Option<PathBuf> = None;
    let mut origin: u16 = 0x100;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                usage();
                return;
            }
            "--version" | "-V" => {
                println!("z80-asm {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "-o" | "--output" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("z80-asm: -o requires a path");
                    std::process::exit(1);
                };
                output = Some(PathBuf::from(v));
            }
            "--map" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("z80-asm: --map requires a path");
                    std::process::exit(1);
                };
                map = Some(PathBuf::from(v));
            }
            "--org" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("z80-asm: --org requires an address");
                    std::process::exit(1);
                };
                match parse_num(v) {
                    Ok(v) => origin = v,
                    Err(e) => {
                        eprintln!("z80-asm: {e}");
                        std::process::exit(1);
                    }
                }
            }
            other if other.starts_with('-') => {
                eprintln!("z80-asm: unknown option '{other}'");
                std::process::exit(1);
            }
            path => {
                if input.is_some() {
                    eprintln!("z80-asm: unexpected argument '{path}'");
                    std::process::exit(1);
                }
                input = Some(PathBuf::from(path));
            }
        }
        i += 1;
    }
    let Some(input) = input else {
        usage();
        std::process::exit(1);
    };
    let source = match std::fs::read_to_string(&input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("z80-asm: {}: {e}", input.display());
            std::process::exit(1);
        }
    };
    let asm = match assemble_detailed(&source, origin) {
        Ok(a) => a,
        Err(d) => {
            eprintln!(
                "{}:{}:{}: error: {}",
                input.display(),
                d.line,
                d.column,
                d.msg
            );
            std::process::exit(1);
        }
    };
    let output = output.unwrap_or_else(|| input.with_extension("bin"));
    if let Err(e) = std::fs::write(&output, &asm.bytes) {
        eprintln!("z80-asm: {}: {e}", output.display());
        std::process::exit(1);
    }
    if let Some(map_path) = map {
        if let Err(e) = write_map(&map_path, &input, origin, &asm) {
            eprintln!("z80-asm: {}: {e}", map_path.display());
            std::process::exit(1);
        }
    }
}
