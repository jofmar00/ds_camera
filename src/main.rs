#![no_main]
#![no_std]

mod avi;
mod nds;

use avi::AviRecorder;
use libnds_sys::println;
use nds::Camera;

#[unsafe(no_mangle)]
extern "C" fn main() -> ! {
    run()
}

const CAMERA_NDMA_CHANNEL: u8 = 1;
const VIDEO_PATH: &str = "sd:/DCIM/100DSI00/VIDEO.AVI";

fn run() -> ! {
    nds::init_console();
    if !nds::is_dsi_mode() {
        println!("Must run in DSi mode to use the camera");
        loop {
            nds::wait_for_vblank();
        }
    }

    if !nds::camera_init() {
        println!("Camera initialization failed");
        loop {
            nds::wait_for_vblank();
        }
    }

    let fs_ready = nds::init_filesystem();
    if !fs_ready {
        println!("No SD card, recording disabled");
    }

    let mut preview = nds::CameraPreview::init(Camera::Outer, CAMERA_NDMA_CHANNEL);
    println!("Press A to swap camera");
    if fs_ready {
        println!("Press R to start/stop recording");
    }

    let mut recorder: Option<AviRecorder> = None;

    loop {
        nds::wait_for_vblank();

        preview.tick(|frame| {
            let ok = recorder.as_mut().map_or(true, |rec| rec.write_frame(frame));
            if !ok {
                println!("Write failed, stopping recording");
                recorder = None;
            }
        });

        nds::scan_keys();
        if nds::key_a_pressed() {
            preview.swap_camera();
        }

        if fs_ready && nds::key_r_pressed() {
            match recorder.take() {
                Some(rec) => {
                    if rec.finish() {
                        println!("Saved {}", VIDEO_PATH);
                    } else {
                        println!("Failed to finalize recording");
                    }
                }
                None => match AviRecorder::create(VIDEO_PATH) {
                    Some(rec) => {
                        recorder = Some(rec);
                        println!("Recording...");
                    }
                    None => nds::perror("Could not create file"),
                },
            }
        }
    }
}
