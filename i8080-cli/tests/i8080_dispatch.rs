use i8080_cli::{dispatch, Action};

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_string()).collect()
}

/// CLI argument dispatch: cpm/asm/play map to their actions, no/unknown
/// arguments fall through to the menu.
#[test]
fn argument_dispatch() {
    assert_eq!(
        dispatch(&args(&["cpm", "hello.com"])),
        Action::Cpm {
            file: "hello.com".into()
        }
    );
    assert_eq!(
        dispatch(&args(&["asm", "game.asm", "-o", "game.bin"])),
        Action::Asm {
            src: "game.asm".into(),
            out: Some("game.bin".into()),
        }
    );
    assert_eq!(dispatch(&args(&["play"])), Action::Play);
    assert_eq!(dispatch(&args(&[])), Action::Menu);
    assert_eq!(dispatch(&args(&["bogus"])), Action::Menu);
}
