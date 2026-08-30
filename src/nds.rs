//! Safe wrappers around the `libnds_sys` FFI this program needs.
//! All `unsafe` lives here; `main.rs` and `avi.rs` stay safe.

use libnds_sys::arm9_bindings as sys;

// Not part of the bindgen wrapper; declared directly since both are already
// linked in via libnds9/libc.
unsafe extern "C" {
    fn fatInitDefault() -> bool;
    fn mkdir(path: *const core::ffi::c_char, mode: u32) -> core::ffi::c_int;
}

/// Copies `s` into a stack buffer with a trailing nul and hands it to `f`.
/// Returns `None` if `s` doesn't fit.
fn with_cstr<T>(s: &str, f: impl FnOnce(*const core::ffi::c_char) -> T) -> Option<T> {
    const MAX_LEN: usize = 128;
    if s.len() >= MAX_LEN {
        return None;
    }
    let mut buf = [0u8; MAX_LEN];
    buf[..s.len()].copy_from_slice(s.as_bytes());
    Some(f(buf.as_ptr() as *const core::ffi::c_char))
}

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

/// Call once per frame, before [`key_a_pressed`]/[`key_r_pressed`].
pub fn scan_keys() {
    unsafe { sys::scanKeys() };
}

pub fn key_a_pressed() -> bool {
    unsafe { sys::keysDown() & sys::KEY_A != 0 }
}

pub fn key_r_pressed() -> bool {
    unsafe { sys::keysDown() & sys::KEY_R != 0 }
}

/// Prints `msg: <reason the last libc call failed>` to the console.
pub fn perror(msg: &str) {
    with_cstr(msg, |c_msg| unsafe { sys::perror(c_msg) });
}

/// Mounts the SD card and creates `/DCIM/100DSI00` (the same path real DSi
/// photos/videos live in) if it doesn't exist yet. Returns `false` if there
/// is no SD card to mount.
pub fn init_filesystem() -> bool {
    if !unsafe { fatInitDefault() } {
        return false;
    }
    for dir in ["sd:/DCIM", "sd:/DCIM/100DSI00"] {
        let result = with_cstr(dir, |p| unsafe { mkdir(p, 0o777) });
        if result != Some(0) {
            perror(dir);
        }
    }
    true
}

/// A file opened for writing. Closed automatically when dropped.
pub struct File(*mut sys::FILE);

impl File {
    /// Creates (or overwrites) a file for writing. `None` if it couldn't be
    /// opened, or if `path` is too long.
    pub fn create(path: &str) -> Option<File> {
        with_cstr(path, |c_path| {
            let handle = unsafe { sys::fopen(c_path, b"wb\0".as_ptr() as *const core::ffi::c_char) };
            if handle.is_null() {
                None
            } else {
                Some(File(handle))
            }
        })?
    }

    /// Writes `data` in full. Returns `false` on a short write.
    pub fn write(&mut self, data: &[u8]) -> bool {
        let written =
            unsafe { sys::fwrite(data.as_ptr() as *const core::ffi::c_void, 1, data.len() as u32, self.0) };
        written as usize == data.len()
    }

    /// Seeks to an absolute byte offset from the start of the file.
    pub fn seek_from_start(&mut self, offset: u32) -> bool {
        unsafe { sys::fseek(self.0, offset as core::ffi::c_long, sys::SEEK_SET as core::ffi::c_int) == 0 }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        unsafe { sys::fclose(self.0) };
    }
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

/// Must be called once before selecting a camera or starting a transfer.
/// Returns `false` on failure (e.g. not running in DSi mode).
pub fn camera_init() -> bool {
    unsafe { sys::cameraInit() }
}

/// Returns `false` on failure.
pub fn camera_select(camera: Camera) -> bool {
    unsafe { sys::cameraSelect(camera.as_sys()) }
}

/// A live camera preview rendered as a 256x256 16-bit bitmap on background
/// layer 3 of the main screen. Frames actually fill the top
/// `FRAME_WIDTH`x`FRAME_HEIGHT` of it.
pub struct CameraPreview {
    bg_id: core::ffi::c_int,
    ndma_channel: u8,
    camera: Camera,
    frame_ready: bool,
}

impl CameraPreview {
    /// Raw pixel dimensions of a preview frame, as written by the camera
    /// hardware in preview mode (matches the main screen's resolution).
    pub const FRAME_WIDTH: usize = 256;
    pub const FRAME_HEIGHT: usize = 192;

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
            frame_ready: false,
        }
    }

    /// Call once per frame (e.g. right after `wait_for_vblank`). If a
    /// previous transfer has just finished, `on_frame` runs once with that
    /// frame's raw pixel bytes (`FRAME_WIDTH * FRAME_HEIGHT * 2` bytes,
    /// packed YUY2/YUV422 — exactly what the hardware writes) before the
    /// next transfer is started; pass a no-op if you only care about the
    /// live on-screen preview.
    pub fn tick(&mut self, on_frame: impl FnOnce(&[u8])) {
        unsafe {
            let idle = sys::ndmaBusy(self.ndma_channel) == 0 || !sys::cameraTransferActive();
            if !idle {
                return;
            }

            let buffer = sys::bgGetGfxPtr(self.bg_id);
            if self.frame_ready {
                let frame = core::slice::from_raw_parts(
                    buffer as *const u8,
                    Self::FRAME_WIDTH * Self::FRAME_HEIGHT * 2,
                );
                on_frame(frame);
            }

            sys::cameraStartTransfer(buffer, sys::MCUREG_APT_SEQ_CMD_PREVIEW as u8, self.ndma_channel);
            self.frame_ready = true;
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
        self.frame_ready = false;

        let next = self.camera.other();
        if camera_select(next) {
            self.camera = next;
            true
        } else {
            false
        }
    }
}
