//! Minimal, uncompressed AVI (RIFF) writer for the camera's raw YUY2/YUV422
//! preview frames. Does no FFI of its own; all I/O goes through
//! [`crate::nds::File`].

use crate::nds::{CameraPreview, File};

const WIDTH: u32 = CameraPreview::FRAME_WIDTH as u32;
const HEIGHT: u32 = CameraPreview::FRAME_HEIGHT as u32;
/// YUY2/YUV422 packed: 2 bytes per pixel.
const BYTES_PER_FRAME: u32 = WIDTH * HEIGHT * 2;
/// Frame rate baked into the header. The real capture cadence isn't
/// timestamped, so if it drifts from this the clip will play back too fast
/// or too slow.
const ASSUMED_FPS: u32 = 15;

fn w16(file: &mut File, v: u16) -> bool {
    file.write(&v.to_le_bytes())
}

fn w32(file: &mut File, v: u32) -> bool {
    file.write(&v.to_le_bytes())
}

fn wi32(file: &mut File, v: i32) -> bool {
    file.write(&v.to_le_bytes())
}

/// Writes the fixed-size (224-byte) RIFF/AVI header, with `frame_count`
/// baked into every field that depends on it. Called once when the file is
/// created (with `frame_count = 0`) and again, after seeking back to byte 0,
/// once the real count is known — it always writes exactly the same number
/// of bytes, so the second write can't disturb the frame data after it.
fn write_header(file: &mut File, frame_count: u32) -> bool {
    let frame_chunk_bytes = 8 + BYTES_PER_FRAME;
    let movi_list_size = 4 + frame_count * frame_chunk_bytes;
    let riff_size = 216 + frame_count * frame_chunk_bytes;

    file.write(b"RIFF")
        && w32(file, riff_size)
        && file.write(b"AVI ")
        // hdrl
        && file.write(b"LIST")
        && w32(file, 192) // "hdrl" + avih chunk + strl list
        && file.write(b"hdrl")
        // avih (MainAVIHeader, 56 bytes)
        && file.write(b"avih")
        && w32(file, 56)
        && w32(file, 1_000_000 / ASSUMED_FPS) // dwMicroSecPerFrame
        && w32(file, BYTES_PER_FRAME * ASSUMED_FPS) // dwMaxBytesPerSec
        && w32(file, 0) // dwPaddingGranularity
        && w32(file, 0) // dwFlags
        && w32(file, frame_count) // dwTotalFrames
        && w32(file, 0) // dwInitialFrames
        && w32(file, 1) // dwStreams
        && w32(file, BYTES_PER_FRAME) // dwSuggestedBufferSize
        && w32(file, WIDTH)
        && w32(file, HEIGHT)
        && w32(file, 0) && w32(file, 0) && w32(file, 0) && w32(file, 0) // dwReserved[4]
        // strl
        && file.write(b"LIST")
        && w32(file, 116) // "strl" + strh chunk + strf chunk
        && file.write(b"strl")
        // strh (AVIStreamHeader, 56 bytes)
        && file.write(b"strh")
        && w32(file, 56)
        && file.write(b"vids") // fccType
        && file.write(b"YUY2") // fccHandler
        && w32(file, 0) // dwFlags
        && w16(file, 0) // wPriority
        && w16(file, 0) // wLanguage
        && w32(file, 0) // dwInitialFrames
        && w32(file, 1) // dwScale
        && w32(file, ASSUMED_FPS) // dwRate (dwRate/dwScale = fps)
        && w32(file, 0) // dwStart
        && w32(file, frame_count) // dwLength
        && w32(file, BYTES_PER_FRAME) // dwSuggestedBufferSize
        && w32(file, 0xFFFF_FFFF) // dwQuality (default)
        && w32(file, 0) // dwSampleSize (0 = one chunk per frame)
        && w16(file, 0) && w16(file, 0) && w16(file, 0) && w16(file, 0) // rcFrame
        // strf (BITMAPINFOHEADER, 40 bytes)
        && file.write(b"strf")
        && w32(file, 40)
        && w32(file, 40) // biSize
        && wi32(file, WIDTH as i32) // biWidth
        && wi32(file, -(HEIGHT as i32)) // biHeight: negative = top-down rows
        && w16(file, 1) // biPlanes
        && w16(file, 16) // biBitCount
        && file.write(b"YUY2") // biCompression
        && w32(file, BYTES_PER_FRAME) // biSizeImage
        && wi32(file, 0) && wi32(file, 0) // biX/YPelsPerMeter
        && w32(file, 0) && w32(file, 0) // biClrUsed, biClrImportant
        // movi (frame chunks are appended separately by `write_frame`)
        && file.write(b"LIST")
        && w32(file, movi_list_size)
        && file.write(b"movi")
}

/// Records camera preview frames to an uncompressed AVI file.
pub struct AviRecorder {
    file: File,
    frame_count: u32,
}

impl AviRecorder {
    /// Creates `path` and writes a placeholder header. `None` on failure.
    pub fn create(path: &str) -> Option<Self> {
        let mut file = File::create(path)?;
        if !write_header(&mut file, 0) {
            return None;
        }
        Some(Self { file, frame_count: 0 })
    }

    /// Appends one frame (must be exactly `FRAME_WIDTH * FRAME_HEIGHT * 2`
    /// bytes, as produced by [`CameraPreview::tick`]). Returns `false` on a
    /// write error.
    pub fn write_frame(&mut self, frame: &[u8]) -> bool {
        let ok = self.file.write(b"00dc") && w32(&mut self.file, BYTES_PER_FRAME) && self.file.write(frame);
        if ok {
            self.frame_count += 1;
        }
        ok
    }

    /// Patches the header with the real frame count and closes the file.
    /// Returns `false` if the patch couldn't be written.
    pub fn finish(mut self) -> bool {
        self.file.seek_from_start(0) && write_header(&mut self.file, self.frame_count)
    }
}
