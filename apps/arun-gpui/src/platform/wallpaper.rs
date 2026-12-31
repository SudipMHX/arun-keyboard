//! Desktop wallpaper extraction, GPU blur preparation, and accent color analysis.

use std::path::PathBuf;
use std::sync::Arc;

/// Cached desktop wallpaper prepared for Smooth glass backdrop rendering.
#[derive(Clone)]
pub struct WallpaperSnapshot {
    /// Downscaled and blurred BGRA image ready for `gpui::img(...)`.
    pub render_image: Arc<gpui::RenderImage>,
    /// Pixel width of `render_image`.
    pub width: u32,
    /// Pixel height of `render_image`.
    pub height: u32,
    /// Vivid dominant accent extracted from the wallpaper (`0xRRGGBB`), if chromatic.
    pub dominant_rgb: Option<u32>,
    /// Content signature used to skip redundant reloads when the wallpaper file did not change.
    pub signature: u64,
}

impl std::fmt::Debug for WallpaperSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WallpaperSnapshot")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("dominant_rgb", &self.dominant_rgb)
            .field("signature", &self.signature)
            .finish()
    }
}

/// Loads, downscales, blurs, and extracts the dominant accent color from the Windows wallpaper.
#[cfg(windows)]
pub fn load_blurred_wallpaper() -> Option<WallpaperSnapshot> {
    let path = active_wallpaper_path()?;
    let meta = std::fs::metadata(&path).ok()?;
    let modified_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let signature = meta.len().wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ modified_ns;

    let (width, height, mut bgra) = decode_wallpaper_scaled_bgra(&path, 480)?;
    if width == 0 || height == 0 || bgra.len() != (width * height * 4) as usize {
        return None;
    }

    let dominant_rgb = dominant_accent_from_bgra(&bgra);
    blur_bgra_3_pass(&mut bgra, width as usize, height as usize, 9);

    let img_buf = image::RgbaImage::from_raw(width, height, bgra)?;
    let frame = image::Frame::new(img_buf);
    let render_image = Arc::new(gpui::RenderImage::new([frame]));

    Some(WallpaperSnapshot {
        render_image,
        width,
        height,
        dominant_rgb,
        signature,
    })
}

#[cfg(not(windows))]
pub fn load_blurred_wallpaper() -> Option<WallpaperSnapshot> {
    None
}

#[cfg(windows)]
fn active_wallpaper_path() -> Option<PathBuf> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};

    struct ComScope(bool);
    impl Drop for ComScope {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: Paired with a successful `CoInitializeEx` on this thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    // SAFETY: Standard per-thread COM initialization.
    let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let _com = ComScope(hr.is_ok());

    let com_res: Option<PathBuf> = unsafe {
        let wall: Result<IDesktopWallpaper, _> = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL);
        wall.ok().and_then(|wp| {
            let monitor: PWSTR = wp.GetMonitorDevicePathAt(0).ok()?;
            let path_res = if !monitor.0.is_null() {
                wp.GetWallpaper(PCWSTR(monitor.0))
            } else {
                wp.GetWallpaper(PCWSTR::null())
            };
            if !monitor.0.is_null() {
                CoTaskMemFree(Some(monitor.0.cast()));
            }
            let path_pwstr = path_res.ok()?;
            let out = if !path_pwstr.0.is_null() {
                let s = path_pwstr.to_string().ok();
                CoTaskMemFree(Some(path_pwstr.0.cast()));
                s.filter(|p| !p.trim().is_empty()).map(PathBuf::from)
            } else {
                None
            };
            out
        })
    };

    if let Some(path) = com_res.filter(|p| p.is_file()) {
        return Some(path);
    }

    let appdata = std::env::var_os("APPDATA")?;
    let themes_dir = PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Themes");
    for candidate in ["TranscodedWallpaper", "TranscodedWallpaper.jpg"] {
        let p = themes_dir.join(candidate);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[cfg(windows)]
fn decode_wallpaper_scaled_bgra(path: &std::path::Path, max_edge: u32) -> Option<(u32, u32, Vec<u8>)> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory,
        WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
        WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR::from_raw(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;

        let mut src_w = 0u32;
        let mut src_h = 0u32;
        frame.GetSize(&mut src_w, &mut src_h).ok()?;
        if src_w == 0 || src_h == 0 {
            return None;
        }

        let long_edge = src_w.max(src_h);
        let (dst_w, dst_h) = if long_edge > max_edge {
            let scale = max_edge as f32 / long_edge as f32;
            (
                ((src_w as f32 * scale).round() as u32).max(1),
                ((src_h as f32 * scale).round() as u32).max(1),
            )
        } else {
            (src_w, src_h)
        };

        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, dst_w, dst_h, WICBitmapInterpolationModeFant)
            .ok()?;

        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;

        let stride = dst_w.saturating_mul(4);
        let total = stride.saturating_mul(dst_h) as usize;
        let mut buffer = vec![0u8; total];
        converter.CopyPixels(std::ptr::null(), stride, &mut buffer).ok()?;
        Some((dst_w, dst_h, buffer))
    }
}

/// Extracts the most prominent chromatic accent (`0xRRGGBB`) from a BGRA image buffer.
pub fn dominant_accent_from_bgra(bgra: &[u8]) -> Option<u32> {
    if bgra.len() < 4 {
        return None;
    }

    const BUCKETS: usize = 36;
    let mut scores = [0.0f32; BUCKETS];
    let mut r_sum = [0.0f32; BUCKETS];
    let mut g_sum = [0.0f32; BUCKETS];
    let mut b_sum = [0.0f32; BUCKETS];

    let pixel_count = bgra.len() / 4;
    let step = (pixel_count / 2400).max(1);

    for idx in (0..pixel_count).step_by(step) {
        let off = idx * 4;
        let b = bgra[off] as f32 / 255.0;
        let g = bgra[off + 1] as f32 / 255.0;
        let r = bgra[off + 2] as f32 / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let l = (max + min) * 0.5;
        if delta < 0.08 || !(0.12..=0.88).contains(&l) {
            continue;
        }

        let s = delta / (1.0 - (2.0 * l - 1.0).abs()).max(0.001);
        if s < 0.18 {
            continue;
        }

        let mut h = if (max - r).abs() < 1e-6 {
            ((g - b) / delta).rem_euclid(6.0)
        } else if (max - g).abs() < 1e-6 {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        h *= 60.0;

        let bucket = ((h / 10.0).floor() as usize).min(BUCKETS - 1);
        let luma_bias = 1.0 - ((l - 0.52).abs() * 1.35).min(0.8);
        let weight = s * s * luma_bias;
        scores[bucket] += weight;
        r_sum[bucket] += r * weight;
        g_sum[bucket] += g * weight;
        b_sum[bucket] += b * weight;
    }

    let (best, &best_score) = scores
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if best_score <= 0.01 {
        return None;
    }

    let r = (r_sum[best] / best_score).clamp(0.0, 1.0);
    let g = (g_sum[best] / best_score).clamp(0.0, 1.0);
    let b = (b_sum[best] / best_score).clamp(0.0, 1.0);

    let r8 = (r * 255.0).round() as u32;
    let g8 = (g * 255.0).round() as u32;
    let b8 = (b * 255.0).round() as u32;
    Some((r8 << 16) | (g8 << 8) | b8)
}

/// Applies a fast 3-pass separable box blur (Gaussian approximation) on BGRA pixels
/// and ensures full opacity (`A = 255`) for clean backdrop layering.
pub fn blur_bgra_3_pass(bgra: &mut [u8], width: usize, height: usize, radius: usize) {
    if width == 0 || height == 0 || bgra.len() < width * height * 4 {
        return;
    }
    for chunk in bgra.chunks_exact_mut(4) {
        chunk[3] = 255;
    }
    if radius == 0 {
        return;
    }

    let mut scratch = vec![0u8; width * height * 4];
    for _ in 0..3 {
        box_blur_horizontal(bgra, &mut scratch, width, height, radius);
        box_blur_vertical(&scratch, bgra, width, height, radius);
    }
}

fn box_blur_horizontal(
    src: &[u8],
    dst: &mut [u8],
    width: usize,
    height: usize,
    radius: usize,
) {
    let window = (radius * 2 + 1) as u32;
    for y in 0..height {
        let row = y * width * 4;
        let first = row;
        let last = row + (width - 1) * 4;

        let mut sb = src[first] as u32 * (radius as u32 + 1);
        let mut sg = src[first + 1] as u32 * (radius as u32 + 1);
        let mut sr = src[first + 2] as u32 * (radius as u32 + 1);

        for x in 1..=radius {
            let cx = x.min(width - 1);
            let p = row + cx * 4;
            sb += src[p] as u32;
            sg += src[p + 1] as u32;
            sr += src[p + 2] as u32;
        }

        for x in 0..width {
            let out = row + x * 4;
            dst[out] = (sb / window) as u8;
            dst[out + 1] = (sg / window) as u8;
            dst[out + 2] = (sr / window) as u8;
            dst[out + 3] = 255;

            let left_idx = if x >= radius {
                row + (x - radius) * 4
            } else {
                first
            };
            let right_idx = if x + radius + 1 < width {
                row + (x + radius + 1) * 4
            } else {
                last
            };

            sb = sb + src[right_idx] as u32 - src[left_idx] as u32;
            sg = sg + src[right_idx + 1] as u32 - src[left_idx + 1] as u32;
            sr = sr + src[right_idx + 2] as u32 - src[left_idx + 2] as u32;
        }
    }
}

fn box_blur_vertical(
    src: &[u8],
    dst: &mut [u8],
    width: usize,
    height: usize,
    radius: usize,
) {
    let window = (radius * 2 + 1) as u32;
    let stride = width * 4;
    for x in 0..width {
        let col = x * 4;
        let first = col;
        let last = (height - 1) * stride + col;

        let mut sb = src[first] as u32 * (radius as u32 + 1);
        let mut sg = src[first + 1] as u32 * (radius as u32 + 1);
        let mut sr = src[first + 2] as u32 * (radius as u32 + 1);

        for y in 1..=radius {
            let cy = y.min(height - 1);
            let p = cy * stride + col;
            sb += src[p] as u32;
            sg += src[p + 1] as u32;
            sr += src[p + 2] as u32;
        }

        for y in 0..height {
            let out = y * stride + col;
            dst[out] = (sb / window) as u8;
            dst[out + 1] = (sg / window) as u8;
            dst[out + 2] = (sr / window) as u8;
            dst[out + 3] = 255;

            let top_idx = if y >= radius {
                (y - radius) * stride + col
            } else {
                first
            };
            let bot_idx = if y + radius + 1 < height {
                (y + radius + 1) * stride + col
            } else {
                last
            };

            sb = sb + src[bot_idx] as u32 - src[top_idx] as u32;
            sg = sg + src[bot_idx + 1] as u32 - src[top_idx + 1] as u32;
            sr = sr + src[bot_idx + 2] as u32 - src[top_idx + 2] as u32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dominant_accent_ignores_grayscale_and_finds_warm_orange() {
        let gray = [120u8, 120, 120, 255].repeat(32);
        assert_eq!(dominant_accent_from_bgra(&gray), None);

        // Warm sunrise orange in BGRA (B=53, G=107, R=255)
        let orange = [53u8, 107, 255, 255].repeat(64);
        let rgb = dominant_accent_from_bgra(&orange).expect("orange accent");
        assert_eq!(rgb, 0xFF6B35);
    }

    #[test]
    fn three_pass_blur_smooths_edges_and_preserves_alpha() {
        let mut pixels = vec![0u8; 8 * 8 * 4];
        for p in pixels.chunks_exact_mut(4).take(32) {
            p.copy_from_slice(&[0, 0, 255, 120]);
        }
        blur_bgra_3_pass(&mut pixels, 8, 8, 2);
        assert!(pixels.chunks_exact(4).all(|p| p[3] == 255));
        let mid_top = pixels[3 * 8 * 4 + 2];
        let mid_bot = pixels[4 * 8 * 4 + 2];
        assert!(mid_top < 255 && mid_top > 0);
        assert!(mid_bot > 0 && mid_bot < mid_top);
    }
}
