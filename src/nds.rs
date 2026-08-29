//! Safe wrappers around the `libnds_sys` FFI calls this program needs.
//!
//! Every `unsafe` block in this project lives in this file, each next to a
//! `// SAFETY:` comment justifying it. `main.rs` calls only the safe types
//! and functions exported here and contains no `unsafe` itself.

use libnds_sys::arm9_bindings as sys;

/// Initializes the default text console used by `println!`/`print!`.
pub fn init_console() {
    // SAFETY: sets up a default console on BG0; safe to call once at
    // startup, no preconditions.
    unsafe { sys::consoleDemoInit() };
}
