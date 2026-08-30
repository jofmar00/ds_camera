#![no_main]
#![no_std]

mod nds;

use libnds_sys::println;
use nds::Camera;

#[unsafe(no_mangle)]
extern "C" fn main() -> ! {
    // This is the only place in the crate that has to cross the C ABI
    // boundary; everything it calls from here on is safe Rust.
    run()
}

const CAMERA_NDMA_CHANNEL: u8 = 1;

fn run() -> ! {
    nds::init_console();
    if !nds::is_dsi_mode() {
        println!("[!] Must run in DSi to use the camera!");
        loop {
            nds::wait_for_vblank();
        }
    }

    println!("[+] Initializing camera...");
    if !nds::camera_init() {
        println!("[!] Camera initialization failed!");
        loop {
            nds::wait_for_vblank();
        }
    }

    let mut preview = nds::CameraPreview::init(Camera::Outer, CAMERA_NDMA_CHANNEL);
    println!("[+] Press A to swap camera");

    loop {
        nds::wait_for_vblank();
        preview.update();

        nds::scan_keys();
        if nds::key_a_pressed() {
            preview.swap_camera();
        }
    }
}
