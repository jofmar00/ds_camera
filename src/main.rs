#![no_main]
#![no_std]

mod nds;

use libnds_sys::println;

#[unsafe(no_mangle)]
extern "C" fn main() -> ! {
    // This is the only place in the crate that has to cross the C ABI
    // boundary; everything it calls from here on is safe Rust.
    run()
}

fn run() -> ! {
    nds::init_console();
    println!("Hello, world!");
    loop {}
}
