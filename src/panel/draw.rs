use super::{Action, Activity, HEIGHT, PLAYER_HEIGHT, WIDTH, sharing, text};
use tiny_skia::*;
use windows_sys::Win32::Graphics::Gdi::HDC;

// The DIB backing the window uses premultiplied BGRA.
fn color(rgb: u32, alpha: u8) -> Color {
    Color::from_rgba8(rgb as u8, (rgb >> 8) as u8, (rgb >> 16) as u8, alpha)
}

fn solid(rgb: u32, alpha: u8) -> Shader<'static> {
    Shader::SolidColor(color(rgb, alpha))
}

fn gradient(a: (f32, f32), b: (f32, f32), colors: &[u32], opacity: u8) -> Shader<'static> {
    let stops = colors
        .iter()
        .enumerate()
        .map(|(i, rgb)| {
            GradientStop::new(i as f32 / (colors.len() - 1) as f32, color(*rgb, opacity))
        })
        .collect();
    LinearGradient::new(
        Point::from_xy(a.0, a.1),
        Point::from_xy(b.0, b.1),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap()
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let mut p = PathBuilder::new();
    let (a, b, k) = (x + w, y + h, r * 0.448);
    p.move_to(x + r, y);
    p.line_to(a - r, y);
    p.cubic_to(a - k, y, a, y + k, a, y + r);
    p.line_to(a, b - r);
    p.cubic_to(a, b - k, a - k, b, a - r, b);
    p.line_to(x + r, b);
    p.cubic_to(x + k, b, x, b - k, x, b - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish().unwrap()
}

fn circle(x: f32, y: f32, r: f32) -> Path {
    PathBuilder::from_circle(x, y, r).unwrap()
}

struct Canvas {
    pixels: Pixmap,
    transform: Transform,
}

impl Canvas {
    fn fill(&mut self, path: Path, shader: Shader) {
        let paint = Paint {
            shader,
            ..Default::default()
        };
        self.pixels
            .fill_path(&path, &paint, FillRule::Winding, self.transform, None);
    }

    fn stroke(&mut self, path: Path, width: f32, shader: Shader) {
        let paint = Paint {
            shader,
            ..Default::default()
        };
        let style = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        self.pixels
            .stroke_path(&path, &paint, &style, self.transform, None);
    }

    fn cover(&mut self, track: Option<&Activity>) {
        let tile = rounded(19., 15., 72., 72., 14.);
        self.fill(rounded(19., 18., 72., 72., 14.), solid(0x584c7c, 28));
        if let Some(art) = track.and_then(crate::cover::current) {
            let size = 72. / art.width() as f32;
            let shader = Pattern::new(
                art.as_ref().as_ref(),
                SpreadMode::Pad,
                FilterQuality::Bicubic,
                1.,
                Transform::from_row(size, 0., 0., size, 19., 15.),
            );
            self.fill(tile.clone(), shader);
        } else {
            self.fill(
                tile.clone(),
                gradient((19., 15.), (91., 87.), &[0xc0b3eb, 0xe9bfd7], 255),
            );
            let mut note = PathBuilder::new();
            note.move_to(46., 61.);
            note.line_to(46., 39.);
            note.line_to(68., 34.);
            note.line_to(68., 56.);
            self.stroke(note.finish().unwrap(), 4., solid(0xffffff, 245));
            for (x, y) in [(41., 62.), (63., 57.)] {
                self.fill(rounded(x - 7., y - 5., 14., 10., 5.), solid(0xffffff, 245));
            }
        }
        self.stroke(tile, 1., solid(0xffffff, 95));
    }

    fn share_row(&mut self, online: bool, hover: bool) {
        let row = rounded(14., 132., 328., 64., 18.);
        self.fill(row.clone(), solid(0xffffff, if hover { 190 } else { 138 }));
        self.stroke(row, 1., solid(0xffffff, 190));

        self.fill(rounded(28., 145., 38., 38., 13.), solid(0xe2dffa, 255));
        let mut controller = PathBuilder::new();
        controller.move_to(38., 157.);
        controller.quad_to(40., 155.5, 43., 155.);
        controller.line_to(44., 157.);
        controller.quad_to(47., 156.5, 50., 157.);
        controller.line_to(51., 155.);
        controller.quad_to(54., 155.5, 56., 157.);
        controller.quad_to(59., 162., 59., 169.);
        controller.quad_to(57., 171., 53., 172.);
        controller.line_to(51.5, 170.);
        controller.line_to(54., 168.5);
        controller.quad_to(47., 171., 40., 168.5);
        controller.line_to(42.5, 170.);
        controller.line_to(41., 172.);
        controller.quad_to(37., 171., 35., 169.);
        controller.quad_to(35., 162., 38., 157.);
        controller.close();
        self.fill(controller.finish().unwrap(), solid(0x7063af, 255));
        for x in [43., 51.] {
            self.fill(circle(x, 164., 2.1), solid(0xf7f5ff, 255));
        }
        self.fill(
            circle(82., 175., 3.5),
            solid(if online { 0x51b594 } else { 0xd8995d }, 255),
        );
        let enabled = sharing();
        let knob = if enabled { 315. } else { 295. };
        self.fill(
            rounded(281., 150., 48., 28., 14.),
            if enabled {
                gradient((281., 150.), (329., 178.), &[0xaa9ae4, 0x8977c9], 255)
            } else {
                solid(0x41385e, 48)
            },
        );
        self.fill(circle(knob, 165., 12.5), solid(0x423353, 40));
        self.fill(circle(knob, 164., 11.5), solid(0xffffff, 255));
    }
}

pub(super) fn paint(
    target: HDC,
    scale: f32,
    online: bool,
    track: Option<&Activity>,
    focus: Option<Action>,
    glass: bool,
) {
    let px = |n: i32| (n as f32 * scale).round() as u32;
    let height = if track.is_some() {
        HEIGHT
    } else {
        HEIGHT - PLAYER_HEIGHT
    };
    let Some(pixels) = Pixmap::new(px(WIDTH), px(height)) else {
        return;
    };
    let mut c = Canvas {
        pixels,
        transform: Transform::from_scale(scale, scale),
    };
    c.fill(
        rounded(-1., -1., 358., height as f32 + 2., 0.),
        gradient(
            (0., 0.),
            (339., 220.),
            &[0xfff1e7, 0xf4efff, 0xeaeafa, 0xe0f3f1],
            if glass { 219 } else { 255 },
        ),
    );
    c.stroke(
        rounded(0.7, 0.7, 354.6, height as f32 - 1.4, 24.),
        1.3,
        solid(0xffffff, 151),
    );
    if track.is_none() {
        c.transform = c.transform.pre_translate(0., -(PLAYER_HEIGHT as f32));
        c.share_row(online, focus == Some(Action::Share));
        text::present(target, &mut c.pixels, scale, online, None, 0);
        return;
    }
    c.cover(track);
    c.fill(
        circle(324., 29., 13.),
        solid(
            0xffffff,
            if focus == Some(Action::Close) {
                245
            } else {
                145
            },
        ),
    );
    let mut cross = PathBuilder::new();
    cross.move_to(320., 25.);
    cross.line_to(328., 33.);
    cross.move_to(320., 33.);
    cross.line_to(328., 25.);
    c.stroke(cross.finish().unwrap(), 1.7, solid(0x544e70, 195));

    let duration = track.map_or(0, |t| t.duration);
    let position = track
        .and_then(|t| {
            t.start.map(|start| {
                let end = if t.playing { crate::now() } else { t.received };
                end.saturating_sub(start).min(duration)
            })
        })
        .unwrap_or(0);
    let inset = if duration >= 3600 { 93. } else { 68. };
    let width = WIDTH as f32 - 2. * inset;
    c.fill(rounded(inset, 104.5, width, 5., 2.5), solid(0x61557f, 37));
    if duration > 0 && position > 0 {
        let progress = (width * position as f32 / duration as f32).max(5.);
        c.fill(
            rounded(inset, 104.5, progress, 5., 2.5),
            gradient(
                (inset, 107.),
                (inset + progress, 107.),
                &[0x8072be, 0xb196da],
                255,
            ),
        );
    }
    c.share_row(online, focus == Some(Action::Share));
    text::present(target, &mut c.pixels, scale, online, track, position);
}
