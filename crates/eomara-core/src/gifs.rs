//! Turns a short clip of the video model (an AVI file with JPEG frames) into a looping GIF.
use crate::err::{ApiError, R};
use std::borrow::Cow;

pub const SIDE: u32 = 480;
pub const FPS: u32 = 16;
const FADE: usize = 6; // frames at the end that fade into the start, so that the loop does not jump
const MAX_FRAMES: usize = 128;
const MAX_BYTES: usize = 6 << 20;

type Frame = Vec<u8>; // RGB

fn damaged() -> ApiError {
    ApiError::new(502, "The clip of the video engine could not be read.")
}

pub fn encode(avi: &[u8]) -> R<Vec<u8>> {
    let mut size = None;
    let mut frames: Vec<Frame> = vec![];
    for raw in avi_frames(avi) {
        let img = image::load_from_memory_with_format(raw, image::ImageFormat::Jpeg)
            .map_err(|_| damaged())?
            .into_rgb8();
        let dim = img.dimensions();
        if dim.0 > SIDE || dim.1 > SIDE || *size.get_or_insert(dim) != dim {
            return Err(damaged());
        }
        frames.push(img.into_raw());
    }
    let (w, h) = size.filter(|_| frames.len() > 1).ok_or_else(damaged)?;
    let frames = close_loop(frames);
    // A clip with a lot of movement or grain can need fewer frames, or fewer colors.
    for (step, colors) in [(1, 256), (2, 256), (2, 48)] {
        let out = write(&frames, w as u16, h as u16, step, colors)?;
        if out.len() <= MAX_BYTES {
            return Ok(out);
        }
    }
    Err(ApiError::new(
        422,
        "The clip has too much detail for a GIF. Try a simpler scene.",
    ))
}

/// The JPEG frames of an AVI file. A damaged file gives fewer frames.
pub(crate) fn avi_frames(avi: &[u8]) -> Vec<&[u8]> {
    let mut out = vec![];
    let Some(at) = avi.windows(4).position(|w| w == b"movi") else {
        return out;
    };
    if !avi.starts_with(b"RIFF") {
        return out;
    }
    let mut rest = &avi[at + 4..];
    while rest.len() >= 8 && &rest[..4] == b"00dc" && out.len() < MAX_FRAMES {
        let n = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
        if n > rest.len() - 8 {
            break;
        }
        out.push(&rest[8..8 + n]);
        rest = &rest[(8 + n + n % 2).min(rest.len())..]; // chunks start at even positions
    }
    out
}

/// Mixes the last frames into the first ones, so that the end meets the start.
fn close_loop(mut frames: Vec<Frame>) -> Vec<Frame> {
    let fade = FADE.min(frames.len() / 3);
    let tail = frames.split_off(frames.len() - fade);
    for (i, last) in tail.iter().enumerate() {
        let share = (i + 1) * 256 / (fade + 1); // of the first frames, growing
        for (a, b) in frames[i].iter_mut().zip(last) {
            *a = ((*a as usize * share + *b as usize * (256 - share)) >> 8) as u8;
        }
    }
    frames.rotate_left(fade);
    frames
}

fn write(frames: &[Frame], w: u16, h: u16, step: usize, colors: usize) -> R<Vec<u8>> {
    let palette = palette_of(frames, colors);
    let flat: Vec<u8> = palette.iter().flatten().copied().collect();
    let mut near = vec![None; 1 << 15];
    let mut out = vec![];
    let fail = |_| ApiError::new(500, "The GIF could not be written.");
    let mut enc = gif::Encoder::new(&mut out, w, h, &flat).map_err(fail)?;
    enc.set_repeat(gif::Repeat::Infinite).map_err(fail)?;
    for f in frames.iter().step_by(step) {
        enc.write_frame(&gif::Frame {
            width: w,
            height: h,
            delay: (100 * step / FPS as usize) as u16,
            buffer: Cow::Owned(indexed(f, w as usize, &palette, &mut near)),
            ..Default::default()
        })
        .map_err(fail)?;
    }
    drop(enc);
    Ok(out)
}

/// A color with 5 bits for each channel, which is as fine as the palette search needs.
fn bucket(c: [u8; 3]) -> usize {
    (c[0] as usize >> 3) << 10 | (c[1] as usize >> 3) << 5 | c[2] as usize >> 3
}

/// Up to `n` colors for all frames together, by median cut. One palette keeps still areas from flickering.
fn palette_of(frames: &[Frame], n: usize) -> Vec<[u8; 3]> {
    let mut counts = vec![0u64; 1 << 15];
    for p in frames.iter().flat_map(|f| f.as_chunks::<3>().0) {
        counts[bucket(*p)] += 1;
    }
    let mid = |v: usize| ((v & 31) << 3 | 4) as u8;
    let all: Vec<([u8; 3], u64)> = counts
        .iter()
        .enumerate()
        .filter(|(_, c)| **c > 0)
        .map(|(i, c)| ([mid(i >> 10), mid(i >> 5), mid(i)], *c))
        .collect();
    let mut boxes = vec![all];
    while boxes.len() < n {
        let best = boxes
            .iter()
            .enumerate()
            .map(|(i, b)| (spread(b), i))
            .max_by_key(|((_, score), _)| *score);
        let Some(((channel, score), at)) = best else {
            break;
        };
        if score == 0 {
            break; // every color has its own box
        }
        let mut b = std::mem::take(&mut boxes[at]);
        b.sort_by_key(|x| x.0[channel]);
        let total: u64 = b.iter().map(|x| x.1).sum();
        let mut half = 0;
        let cut = b
            .iter()
            .position(|x| {
                half += x.1;
                half * 2 >= total
            })
            .map_or(1, |i| i + 1)
            .min(b.len() - 1);
        boxes.push(b.split_off(cut));
        boxes[at] = b;
    }
    boxes
        .iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let total: u64 = b.iter().map(|x| x.1).sum();
            std::array::from_fn(|ch| {
                (b.iter().map(|x| x.0[ch] as u64 * x.1).sum::<u64>() / total) as u8
            })
        })
        .collect()
}

/// The channel in which a box differs most, and how much a cut there would help.
fn spread(b: &[([u8; 3], u64)]) -> (usize, u64) {
    if b.len() < 2 {
        return (0, 0);
    }
    let width = |ch: usize| {
        let values = b.iter().map(|x| x.0[ch]);
        values.clone().max().unwrap_or(0) as u64 - values.min().unwrap_or(0) as u64
    };
    let channel = (0..3).max_by_key(|ch| width(*ch)).unwrap_or(0);
    let total: u64 = b.iter().map(|x| x.1).sum();
    (channel, width(channel) * width(channel) * (1 + total / 64))
}

/// Spreads the rounding error in a fixed pattern, which does not crawl between frames.
const BAYER: [[i32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
fn indexed(f: &Frame, w: usize, palette: &[[u8; 3]], near: &mut [Option<u8>]) -> Vec<u8> {
    f.as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let shift = BAYER[(i / w) & 3][(i % w) & 3] - 7;
            let c = p.map(|v| (v as i32 + shift).clamp(0, 255) as u8);
            *near[bucket(c)].get_or_insert_with(|| {
                let c = c.map(|v| v & !7 | 4);
                let far = |q: &[u8; 3]| -> i32 {
                    (0..3).map(|k| (q[k] as i32 - c[k] as i32).pow(2)).sum()
                };
                (0..palette.len())
                    .min_by_key(|k| far(&palette[*k]))
                    .unwrap_or(0) as u8
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An AVI file, as far as this module reads one, with a gray that gets lighter.
    fn clip(frames: u8) -> Vec<u8> {
        let mut avi = b"RIFF0000AVI LISTmovi".to_vec();
        for i in 0..frames {
            let img = image::RgbImage::from_pixel(16, 16, image::Rgb([i * 8; 3]));
            let mut jpg = std::io::Cursor::new(vec![]);
            img.write_to(&mut jpg, image::ImageFormat::Jpeg).unwrap();
            let jpg = jpg.into_inner();
            avi.extend(b"00dc");
            avi.extend((jpg.len() as u32).to_le_bytes());
            avi.extend(&jpg);
            if jpg.len() % 2 == 1 {
                avi.push(0);
            }
        }
        avi
    }
    #[test]
    fn a_clip_becomes_a_loop() {
        let out = encode(&clip(24)).unwrap();
        assert!(out.starts_with(b"GIF89a"));
        let mut d = gif::DecodeOptions::new().read_info(&out[..]).unwrap();
        let mut n = 0;
        while d.read_next_frame().unwrap().is_some() {
            n += 1;
        }
        assert_eq!(n, 24 - FADE);
    }
    #[test]
    fn a_damaged_clip_is_an_error() {
        assert!(encode(b"RIFFmovi00dc\xff\xff\xff\xff").is_err());
        assert!(encode(&clip(1)).is_err());
        let mut cut = clip(8);
        cut.truncate(cut.len() / 2);
        let _ = encode(&cut); // must not panic
    }
}
