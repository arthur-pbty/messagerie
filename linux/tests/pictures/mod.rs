//! Des images d'essai.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat as Format, Rgba, RgbaImage};

pub const RED: [u8; 4] = [255, 0, 0, 255];
pub const BLUE: [u8; 4] = [0, 0, 255, 255];

pub fn halves(width: u32, height: u32, left: [u8; 4], right: [u8; 4]) -> DynamicImage {
    let side = |x, _| Rgba(if x < width / 2 { left } else { right });
    DynamicImage::from(RgbaImage::from_fn(width, height, side))
}

pub fn bytes(image: &DynamicImage, format: Format) -> Vec<u8> {
    let mut made = Cursor::new(Vec::new());
    let image = if format == Format::Jpeg { image.to_rgb8().into() } else { image.clone() };
    image.write_to(&mut made, format).unwrap();
    made.into_inner()
}

/// Prise de côté, avec son lieu, comme par un téléphone.
pub fn turned() -> Vec<u8> {
    let photo = bytes(&halves(3_000, 2_000, RED, BLUE), Format::Jpeg);
    let mut exif = b"Exif\0\0MM\0\x2A\0\0\0\x08".to_vec();
    // Deux notes : l'appareil, plus loin dans le bloc, et le quart de tour.
    exif.extend([0, 2]);
    exif.extend([0x01, 0x0F, 0, 2, 0, 0, 0, 15, 0, 0, 0, 38]);
    exif.extend([0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0]);
    exif.extend([0, 0, 0, 0]);
    exif.extend(b"TelephoneDeLea\0");
    let size = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
    [&photo[..2], &[0xFF, 0xE1], &size, &exif, &photo[2..]].concat()
}

/// Une image animée : `sides[0]` points de côté pour l'écran, puis pour chaque image.
pub fn moving(sides: &[u16]) -> Vec<u8> {
    let mut made = Vec::new();
    let colors = [255, 0, 0, 0, 0, 255];
    let mut encoder = gif::Encoder::new(&mut made, sides[0], sides[0], &colors).unwrap();
    for (at, &side) in sides[1..].iter().enumerate() {
        let points = vec![(at % 2) as u8; usize::from(side) * usize::from(side)];
        let frame = gif::Frame {
            width: side,
            height: side,
            // Un dixième de seconde.
            delay: 10,
            buffer: points.into(),
            ..gif::Frame::default()
        };
        encoder.write_frame(&frame).unwrap();
    }
    drop(encoder);
    made
}

pub fn near(seen: Rgba<u8>, wanted: [u8; 4]) -> bool {
    seen.0.into_iter().zip(wanted).all(|(seen, wanted)| seen.abs_diff(wanted) < 60)
}
