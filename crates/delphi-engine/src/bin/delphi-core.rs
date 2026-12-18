//! `delphi-core`: the daemon as its own executable, for debugging and the daemon tests. The `delphi` program
//! runs the same code as `delphi __core`, and is the only executable an install needs.

fn main() {
    // The spend reader's VFS, installed before any thread exists, as the `delphi` program does (`specs/149` §10.12 item 4).
    // SAFETY: first statement of `main`; no other thread exists yet.
    unsafe { delphi_engine::spend::install_reader() };
    delphi_engine::core_main::run(std::env::args().skip(1).collect());
}
