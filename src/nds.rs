//! Safe wrappers around the `libnds_sys` FFI this program needs.
//! All `unsafe` lives here; `main.rs` stays safe.

use libnds_sys::arm9_bindings as sys;

pub fn init_console() {
    unsafe { sys::consoleDemoInit() };
}

/// The camera hardware this module drives is DSi-only.
pub fn is_dsi_mode() -> bool {
    unsafe { sys::isDSiMode() }
}

pub fn wait_for_vblank() {
    unsafe { sys::swiWaitForVBlank() };
}

/// Call once per frame, before [`key_a_pressed`].
pub fn scan_keys() {
    unsafe { sys::scanKeys() };
}

pub fn key_a_pressed() -> bool {
    unsafe { sys::keysDown() & sys::KEY_A != 0 }
}

/// One of the two DSi cameras.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Camera {
    /// Faces the player (above the top screen).
    Inner,
    /// Faces away from the player (on the back of the console).
    Outer,
}

impl Camera {
    fn as_sys(self) -> sys::CameraDevice {
        match self {
            Camera::Inner => sys::CAMERA_INNER,
            Camera::Outer => sys::CAMERA_OUTER,
        }
    }

    fn other(self) -> Camera {
        match self {
            Camera::Inner => Camera::Outer,
            Camera::Outer => Camera::Inner,
        }
    }
}

/// Must be called once before selecting a camera or starting a transfer,
/// matched with [`camera_deinit`] before exit. Returns `false` on failure
/// (e.g. not running in DSi mode).
pub fn camera_init() -> bool {
    unsafe { sys::cameraInit() }
}

/// Returns `false` on failure.
pub fn camera_select(camera: Camera) -> bool {
    unsafe { sys::cameraSelect(camera.as_sys()) }
}

/// A live camera preview rendered as a 256x256 16-bit bitmap on background
/// layer 3 of the main screen.
pub struct CameraPreview {
    bg_id: core::ffi::c_int,
    ndma_channel: u8,
    camera: Camera,
}

impl CameraPreview {
    /// `ndma_channel` (0-3) streams frames from the camera into this
    /// background's VRAM; it must not be used by anything else while the
    /// preview is running.
    pub fn init(camera: Camera, ndma_channel: u8) -> Self {
        // SAFETY: BG3 and VRAM bank A are otherwise unused by this program.
        let bg_id = unsafe {
            sys::vramSetBankA(sys::VRAM_A_MAIN_BG);
            sys::videoSetMode(sys::MODE_5_2D);
            sys::bgInit(3, sys::BgType_Bmp16, sys::BgSize_B16_256x256, 0, 0)
        };

        camera_select(camera);

        Self {
            bg_id,
            ndma_channel,
            camera,
        }
    }

    /// Call once per frame (e.g. right after `swiWaitForVBlank`): starts
    /// streaming the next frame if no transfer is still in flight.
    pub fn update(&mut self) {
        unsafe {
            let idle = sys::ndmaBusy(self.ndma_channel) == 0 || !sys::cameraTransferActive();
            if idle {
                let buffer = sys::bgGetGfxPtr(self.bg_id);
                sys::cameraStartTransfer(
                    buffer,
                    sys::MCUREG_APT_SEQ_CMD_PREVIEW as u8,
                    self.ndma_channel,
                );
            }
        }
    }

    /// Switches to the other camera, waiting for any transfer in progress
    /// to finish first. Returns `false` on failure, leaving the previous
    /// camera active.
    pub fn swap_camera(&mut self) -> bool {
        unsafe {
            while sys::ndmaBusy(self.ndma_channel) != 0 {
                sys::swiWaitForVBlank();
            }
            sys::cameraStopTransfer();
        }

        let next = self.camera.other();
        if camera_select(next) {
            self.camera = next;
            true
        } else {
            false
        }
    }
}
