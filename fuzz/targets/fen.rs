//! `cargo fuzz run fen`: see `docs/specs/fuzzing.md`.
#![cfg_attr(fuzzing, no_main)]

#[cfg(fuzzing)]
libfuzzer_sys::fuzz_target!(|data: &[u8]| chesson_fuzz::fen(data));

#[cfg(not(fuzzing))]
fn main() {
    println!("Run this with `cargo fuzz run fen`.");
}
