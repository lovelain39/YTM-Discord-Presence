use super::Activity;
use std::{ptr::null_mut, sync::Once};
use tiny_skia::Pixmap;
use windows_sys::{
    Win32::{Foundation::RECT, Graphics::Gdi::*},
    core::w,
};

fn load_fonts() {
    static REGISTER: Once = Once::new();
    REGISTER.call_once(|| unsafe {
        // Available only inside this process. Windows releases these on exit.
        for bytes in [
            include_bytes!("../../fonts/Nunito-SemiBold.ttf").as_slice(),
            include_bytes!("../../fonts/Nunito-Bold.ttf").as_slice(),
        ] {
            let mut count = 0;
            AddFontMemResourceEx(
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                null_mut(),
                &raw mut count,
            );
        }
    });
}

fn clock(seconds: u64) -> String {
    let minutes = seconds / 60;
    if minutes < 60 {
        format!("{}:{:02}", minutes, seconds % 60)
    } else {
        format!("{}:{:02}:{:02}", minutes / 60, minutes % 60, seconds % 60)
    }
}

// Keep the mask near 4x logical resolution across DPI settings. Grayscale
// coverage avoids ClearType fringes when the compositor blends the glass.
fn blend_mask(surface: &mut Pixmap, mask: &[u8], samples: usize) {
    let stride = surface.width() as usize * samples * 4;
    let area = (samples * samples) as u32;
    for (row, block) in surface
        .data_mut()
        .chunks_exact_mut(stride / samples)
        .zip(mask.chunks_exact(stride * samples))
    {
        for (x, pixel) in row.chunks_exact_mut(4).enumerate() {
            let mut coverage = 0;
            let start = x * samples * 4;
            for line in block.chunks_exact(stride) {
                for sample in line[start..start + samples * 4].chunks_exact(4) {
                    coverage += sample[0] as u32;
                }
            }
            if coverage == 0 {
                continue;
            }
            let alpha = (coverage + area / 2) / area;
            for (dst, ink) in pixel.iter_mut().zip([65, 42, 40, 255]) {
                *dst = ((ink * alpha + *dst as u32 * (255 - alpha) + 127) / 255) as u8;
            }
        }
    }
}

pub(super) fn present(
    target: HDC,
    surface: &mut Pixmap,
    scale: f32,
    online: bool,
    track: Option<&Activity>,
    position: u64,
) {
    load_fonts();
    let samples = (4.0 / scale).round().clamp(2., 4.) as i32;
    let (width, height) = (surface.width() as i32, surface.height() as i32);
    let px = |n: f32| (n * scale * samples as f32).round() as i32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width * samples,
            biHeight: -height * samples,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(target, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            return;
        }
        let dc = CreateCompatibleDC(target);
        if dc.is_null() {
            DeleteObject(bitmap);
            return;
        }
        let old = SelectObject(dc, bitmap);
        let len = surface.data().len() * (samples * samples) as usize;
        bits.write_bytes(0, len);
        SetBkMode(dc, TRANSPARENT as i32);
        let label = |s: &str, x: f32, y: f32, right: f32, size: f32, bold: bool, align: u32| {
            let font = CreateFontW(
                -px(size),
                0,
                0,
                0,
                if bold { 700 } else { 600 },
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                ANTIALIASED_QUALITY as u32,
                0,
                if bold {
                    w!("Nunito")
                } else {
                    w!("Nunito SemiBold")
                },
            );
            let prev = SelectObject(dc, font);
            SetTextColor(dc, if bold { 0xffffff } else { 0xbdbdbd });
            let text: Vec<u16> = s.encode_utf16().collect();
            let mut r = RECT {
                left: px(x),
                top: px(y - size),
                right: px(right),
                bottom: px(y + size),
            };
            DrawTextW(
                dc,
                text.as_ptr(),
                text.len() as i32,
                &mut r,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
            );
            SelectObject(dc, prev);
            DeleteObject(font);
        };
        if let Some(track) = track {
            let title = track.fields["details"].as_str().unwrap_or_default();
            let artist = track.fields["state"].as_str().unwrap_or("YouTube Music");
            let subtitle = if track.playing {
                artist.to_owned()
            } else {
                format!("Paused · {artist}")
            };
            label(title, 106., 38., 303., 22., true, 0);
            label(&subtitle, 107., 65., 335., 17.5, false, 0);
            label(&clock(position), 20., 108., 89., 15.5, false, 0);
            label(
                &clock(track.duration),
                267.,
                108.,
                335.,
                15.5,
                false,
                DT_RIGHT,
            );
        }
        let offset = if track.is_none() {
            super::PLAYER_HEIGHT as f32
        } else {
            0.
        };
        label("Show on Discord", 78., 152. - offset, 274., 17.5, true, 0);
        label(
            if online { "Connected" } else { "Connecting…" },
            92.,
            175. - offset,
            274.,
            15.5,
            false,
            0,
        );
        GdiFlush();
        let mask = std::slice::from_raw_parts_mut(bits.cast::<u8>(), len);
        blend_mask(surface, mask, samples as usize);
        // Reuse the top left of the DIB as a full-resolution back buffer.
        let pitch = width as usize * 4;
        for (dst, src) in mask
            .chunks_exact_mut(pitch * samples as usize)
            .zip(surface.data().chunks_exact(pitch))
        {
            dst[..pitch].copy_from_slice(src);
        }
        BitBlt(target, 0, 0, width, height, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
    }
}

#[test]
fn clock_keeps_hours_for_long_tracks() {
    assert_eq!(clock(90), "1:30");
    assert_eq!(clock(3601), "1:00:01");
}
