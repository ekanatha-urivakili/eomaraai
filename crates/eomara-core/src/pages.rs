//! Draws the pages of a document as pictures, and says which fonts, sizes and colours stand on them.
//!
//! Everything here can fail on a strange file. The callers run it in a thread that may end early without harm.
use hayro::{
    PixmapSettings, RenderCache, RenderSettings,
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, InterpreterSettings, Paint, SoftMask,
        font::{Glyph, GlyphRun},
        interpret_page,
        util::TransformExt,
    },
    hayro_syntax::Pdf,
    kurbo::{BezPath, Rect},
    vello_cpu::color::palette::css::WHITE,
};
use image::{DynamicImage, RgbImage};
use std::{collections::HashMap, io::Cursor};

/// The longest side of a page for a model. More makes the reading slower, and not better.
pub const LONGEST: u32 = 1400;

/// Runs work on a file that nobody has checked, in a thread of its own. It may fail or never end without harm for the rest.
pub async fn guarded<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let job = tokio::task::spawn_blocking(work);
    tokio::time::timeout(std::time::Duration::from_secs(60), job)
        .await
        .ok()?
        .ok()
}
fn open(data: &[u8]) -> Option<Pdf> {
    Pdf::new(data.to_vec()).ok()
}
/// How many pages a PDF has, or 0 when it cannot be drawn.
pub fn count(data: &[u8]) -> usize {
    open(data).map_or(0, |p| p.pages().len())
}
/// The size of a page in points.
pub fn size(data: &[u8], page: usize) -> Option<(f32, f32)> {
    Some(open(data)?.pages().get(page)?.render_dimensions())
}
/// One page as a picture, on white. `page` counts from 0.
pub fn draw(data: &[u8], page: usize, longest: u32) -> Option<RgbImage> {
    let pdf = open(data)?;
    let p = pdf.pages().get(page)?;
    let (w, h) = p.render_dimensions();
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
        return None;
    }
    let scale = longest as f32 / w.max(h);
    if !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    let map = hayro::render(
        p,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    let (w, h) = (u32::from(map.width()), u32::from(map.height()));
    let rgb = map
        .data_as_u8_slice()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    RgbImage::from_raw(w, h, rgb)
}
/// Opens a picture file, at most as large as a model needs it. What can be seen through becomes white.
pub fn picture(data: &[u8], longest: u32) -> Option<RgbImage> {
    let mut r = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut most = image::Limits::default();
    most.max_image_width = Some(16_000);
    most.max_image_height = Some(16_000);
    most.max_alloc = Some(400 << 20);
    r.limits(most);
    let mut img = r.decode().ok()?;
    if img.width().max(img.height()) > longest {
        img = img.resize(longest, longest, image::imageops::FilterType::Triangle);
    }
    if !img.color().has_alpha() {
        return Some(img.into_rgb8());
    }
    let img = img.into_rgba8();
    Some(RgbImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y).0;
        let mix =
            |c: u8| ((u32::from(c) * u32::from(p[3]) + 255 * (255 - u32::from(p[3]))) / 255) as u8;
        image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])])
    }))
}
pub fn jpeg(img: &RgbImage) -> Vec<u8> {
    let mut out = vec![];
    let how = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
    match DynamicImage::ImageRgb8(img.clone()).write_with_encoder(how) {
        Ok(()) => out,
        Err(_) => vec![],
    }
}
/// Whether there is nothing on a picture.
pub fn empty(img: &RgbImage) -> bool {
    let Some(first) = img.pixels().next() else {
        return true;
    };
    let other = |p: &image::Rgb<u8>| (0..3).any(|i| p.0[i].abs_diff(first.0[i]) > 12);
    img.pixels().filter(|p| other(p)).count() * 5000 < img.pixels().len()
}

/// Letters of one font, size and colour.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Type {
    pub font: String,
    /// In tenths of a point.
    pub size: u32,
    pub color: [u8; 3],
    pub bold: bool,
    pub serif: bool,
    pub mono: bool,
}
/// What is drawn on a page, without drawing it.
#[derive(Default, Clone, Copy, Debug)]
pub struct Drawn {
    pub pictures: usize,
    pub shapes: usize,
}
#[derive(Default)]
struct Watcher {
    drawn: Drawn,
    types: HashMap<Type, usize>,
    fonts: HashMap<u128, Option<Type>>,
    /// The names of the fonts on this page that say nothing about themselves, in the order of their use.
    nameless: std::collections::VecDeque<String>,
    named: std::collections::HashSet<String>,
}
/// The fonts of a page whose data has no name in it: the ones that every reader brings along, and those of the older kind.
fn nameless(p: &hayro::hayro_syntax::page::Page<'_>) -> Vec<String> {
    use hayro::hayro_syntax::{
        content::ops::TypedInstruction,
        object::{Dict, Name},
    };
    let mut out = vec![];
    let mut ops = p.typed_operations();
    while let Some(op) = ops.next() {
        let TypedInstruction::TextFont(f) = op else {
            continue;
        };
        let Some(d) = p.resources().get_font(f.0) else {
            continue;
        };
        let is = |n: Option<Name<'_>>| n.map(|n| n.as_str().to_string()).unwrap_or_default();
        let inside = d
            .get::<Dict<'_>>(b"FontDescriptor" as &[u8])
            .is_some_and(|d| {
                d.contains_key(b"FontFile2" as &[u8]) || d.contains_key(b"FontFile3" as &[u8])
            });
        let kind = is(d.get(b"Subtype" as &[u8]));
        let name = is(d.get(b"BaseFont" as &[u8]));
        if kind != "Type0"
            && !(kind == "TrueType" && inside)
            && !name.is_empty()
            && !out.contains(&name)
        {
            out.push(name);
        }
    }
    out
}
fn rgb(p: &Paint) -> [u8; 3] {
    match p {
        Paint::Color(c) => {
            let c = c.to_rgba().to_rgba8();
            [c[0], c[1], c[2]]
        }
        Paint::Pattern(_) => [0; 3],
    }
}
impl<'a> Device<'a> for Watcher {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {
        self.drawn.shapes += 1;
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, how: &DrawMode) {
        if matches!(how, DrawMode::Invisible) {
            return; // the hidden text of a scan has no look
        }
        for g in run.glyphs() {
            let Glyph::Outline(o) = &**g else {
                self.drawn.shapes += 1;
                continue;
            };
            let (nameless, named) = (&mut self.nameless, &mut self.named);
            let known = self
                .fonts
                .entry(o.identifier().font_key())
                .or_insert_with(|| {
                    let Some(f) = o.font_data().filter(|f| f.postscript_name.is_some()) else {
                        let name = std::iter::from_fn(|| nameless.pop_front())
                            .find(|n| named.insert(n.clone()))?;
                        return Some(Type {
                            bold: name.to_lowercase().contains("bold"),
                            font: name,
                            size: 0,
                            color: [0; 3],
                            serif: false,
                            mono: false,
                        });
                    };
                    let name = f.postscript_name?;
                    Some(Type {
                        bold: f.weight.is_some_and(|w| w >= 600)
                            || name.to_lowercase().contains("bold"),
                        font: name,
                        size: 0,
                        color: [0; 3],
                        serif: f.is_serif,
                        mono: f.is_monospace,
                    })
                });
            let Some(known) = known else { continue };
            // The letters are drawn on a square of 1000 units.
            let [_, _, c, d, _, _] = (props.transform * g.transform()).as_coeffs();
            let size = c.hypot(d) * 1000.0;
            let t = Type {
                size: (size * 2.0).round() as u32 * 5,
                color: rgb(&props.paint),
                ..known.clone()
            };
            *self.types.entry(t).or_default() += 1;
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {
        self.drawn.pictures += 1;
    }
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
fn watch(pdf: &Pdf, page: usize, w: &mut Watcher) {
    let Some(p) = pdf.pages().get(page) else {
        return;
    };
    w.nameless = nameless(p).into();
    let (wide, high) = p.render_dimensions();
    let cache = InterpreterCache::new();
    let mut state = Context::new(
        p.initial_transform(true).to_kurbo(),
        Rect::new(0.0, 0.0, wide.into(), high.into()),
        &cache,
        p.xref(),
        InterpreterSettings::default(),
    );
    interpret_page(p, &mut state, w);
}
/// What is drawn on these pages. A page that is missing could not be opened.
pub fn drawn(data: &[u8], pages: &[usize]) -> HashMap<usize, Drawn> {
    if pages.is_empty() {
        return HashMap::new();
    }
    let Some(pdf) = open(data) else {
        return HashMap::new();
    };
    pages
        .iter()
        .take(2000)
        .map(|i| {
            let mut w = Watcher::default();
            watch(&pdf, *i, &mut w);
            (*i, w.drawn)
        })
        .collect()
}
/// How many letters there are of each font, size and colour, on the first pages.
pub fn types(data: &[u8], most: usize) -> Vec<(Type, usize)> {
    let Some(pdf) = open(data) else {
        return vec![];
    };
    let mut w = Watcher::default();
    for i in 0..pdf.pages().len().min(most) {
        watch(&pdf, i, &mut w);
    }
    let mut out: Vec<_> = w.types.into_iter().collect();
    out.sort_by(|a, b| (b.1, &b.0.font, b.0.size).cmp(&(a.1, &a.0.font, a.0.size)));
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fmt::Write;
    /// A page of a notebook: paper, a dark title, small lines and a yellow mark.
    pub fn sheet() -> RgbImage {
        RgbImage::from_fn(300, 400, |x, y| {
            let title = (40..80).contains(&y) && (50..250).contains(&x) && x % 10 < 7;
            let small =
                (150..350).contains(&y) && y % 20 < 8 && (50..250).contains(&x) && x % 5 < 3;
            image::Rgb(if title || small {
                [26, 26, 140]
            } else if (100..130).contains(&y) && (50..200).contains(&x) {
                [250, 230, 90]
            } else {
                [244, 240, 236]
            })
        })
    }
    /// A PDF whose pages are photos, as a phone or a design app makes it.
    pub fn scan(pages: usize) -> Vec<u8> {
        let img = jpeg(&sheet());
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut at = vec![];
        let mut add = |out: &mut Vec<u8>, body: &[u8]| {
            at.push(out.len());
            out.extend(format!("{} 0 obj\n", at.len()).bytes());
            out.extend(body);
            out.extend(b"\nendobj\n");
        };
        let kids: String = (0..pages).fold(String::new(), |mut s, i| {
            let _ = write!(s, "{} 0 R ", i + 5);
            s
        });
        add(&mut out, b"<</Type/Catalog/Pages 2 0 R>>");
        add(
            &mut out,
            format!("<</Type/Pages/Count {pages}/Kids[{kids}]>>").as_bytes(),
        );
        let mut x = format!("<</Type/XObject/Subtype/Image/Width 300/Height 400/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/DCTDecode/Length {}>>stream\n", img.len()).into_bytes();
        x.extend(&img);
        x.extend(b"\nendstream");
        add(&mut out, &x);
        let draw = "q 600 0 0 800 0 0 cm /I Do Q";
        add(
            &mut out,
            format!("<</Length {}>>stream\n{draw}\nendstream", draw.len()).as_bytes(),
        );
        for _ in 0..pages {
            add(&mut out, b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 600 800]/Resources<</XObject<</I 3 0 R>>>>/Contents 4 0 R>>");
        }
        let start = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
        for a in &at {
            out.extend(format!("{a:010} 00000 n \n").bytes());
        }
        out.extend(
            format!(
                "trailer<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF",
                at.len() + 1
            )
            .bytes(),
        );
        out
    }
    #[test]
    fn a_scan_is_drawn() {
        let pdf = scan(2);
        assert_eq!((count(&pdf), size(&pdf, 1)), (2, Some((600.0, 800.0))));
        assert_eq!(drawn(&pdf, &[0])[&0].pictures, 1);
        let img = draw(&pdf, 1, 400).unwrap();
        assert_eq!(img.dimensions(), (300, 400));
        assert!(img.get_pixel(5, 5).0[0] > 235 && !empty(&img));
        assert!(draw(&pdf, 2, 400).is_none() && count(b"%PDF-1.4 nonsense") == 0);
        assert!(empty(&RgbImage::from_pixel(50, 50, image::Rgb([9, 9, 9]))));
    }
    #[test]
    fn letters_have_a_font_and_a_size() {
        let (pdf, _) =
            crate::pdf::write("T", "# Large title\n\nSmall words of a text.\n", vec![]).unwrap();
        let t = types(&pdf, 5);
        assert!(
            t.iter()
                .any(|(t, n)| t.font.contains("Helvetica") && t.bold && *n > 5),
            "{t:?}"
        );
        let sizes: Vec<u32> = t.iter().map(|t| t.0.size).collect();
        assert!(
            sizes.iter().max() > sizes.iter().min() && sizes.iter().all(|s| (60..400).contains(s)),
            "{t:?}"
        );
    }
}
