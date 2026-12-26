//! Alléger une photo avant l'envoi, et ne jamais dessiner une image piégée.

use std::io::Cursor;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use image::{ImageEncoder, ImageFormat as Format, codecs::jpeg::JpegEncoder};
use messagerie_app::{FileKind, ImageFormat};
use messagerie_linux::images::{self, Drawn};

use crate::pictures::{BLUE, RED, bytes, halves, moving, near, turned};

fn contains(all: &[u8], some: &[u8]) -> bool {
    all.windows(some.len()).any(|part| part == some)
}

fn drawn(bytes: Vec<u8>, format: ImageFormat, side: u32) -> Option<Drawn> {
    images::drawn(Cursor::new(bytes), format, side)
}

#[test]
fn a_photo_is_upright_smaller_and_without_its_place() {
    let photo = turned();
    assert!(contains(&photo, b"TelephoneDeLea"));
    let light = images::lighten(&photo).unwrap();
    let FileKind::Image { format, width, height, preview } = light.kind else { panic!() };
    assert_eq!((format, width, height), (ImageFormat::Jpeg, 1_707, 2_560));
    let jpeg = light.jpeg.unwrap();
    assert!(!contains(&jpeg, b"TelephoneDeLea") && !contains(&jpeg, b"Exif"));
    let seen = image::load_from_memory_with_format(&jpeg, Format::Jpeg).unwrap().to_rgba8();
    assert_eq!(seen.dimensions(), (1_707, 2_560));
    // Tournée d'un quart de tour : la gauche est en haut.
    assert!(near(*seen.get_pixel(800, 200), RED) && near(*seen.get_pixel(800, 2_300), BLUE));
    // L'aperçu : quelques couleurs, en JPEG.
    let preview = URL_SAFE_NO_PAD.decode(preview).unwrap();
    let preview = image::load_from_memory_with_format(&preview, Format::Jpeg).unwrap();
    assert_eq!((preview.width(), preview.height()), (16, 24));
    let thumbnail = image::load_from_memory_with_format(&light.thumbnail, Format::Jpeg).unwrap();
    assert_eq!(thumbnail.height(), 256);
}

#[test]
fn what_was_clear_becomes_white() {
    let clear = bytes(&halves(300, 200, [0; 4], BLUE), Format::Png);
    let light = images::lighten(&clear).unwrap();
    let seen = image::load_from_memory(&light.jpeg.unwrap()).unwrap().to_rgba8();
    // Petite, elle garde sa taille.
    assert_eq!(seen.dimensions(), (300, 200));
    assert!(near(*seen.get_pixel(50, 100), [255; 4]) && near(*seen.get_pixel(250, 100), BLUE));
}

/// Son nom peut mentir : c'est ce qu'elle contient qui compte.
#[test]
fn a_gif_keeps_moving() {
    let light = images::lighten(&moving(&[40, 40, 40])).unwrap();
    assert!(light.jpeg.is_none());
    let FileKind::Image { format, width, height, .. } = light.kind else { panic!() };
    assert_eq!((format, width, height), (ImageFormat::Gif, 40, 40));
    assert!(matches!(drawn(moving(&[40, 40, 40]), ImageFormat::Gif, 720), Some(Drawn::Moving(_))));
    assert!(matches!(drawn(moving(&[40, 40]), ImageFormat::Gif, 720), Some(Drawn::Still(_))));
}

#[test]
fn an_unknown_picture_is_not_lightened() {
    assert!(images::lighten(&[1; 500]).is_none());
    assert!(images::lighten(&[]).is_none());
}

/// Les couleurs d'une imprimerie : quatre encres, où la dernière donne du noir.
fn inks() -> Vec<u8> {
    let words = |all: &[u32]| all.iter().flat_map(|one| one.to_be_bytes()).collect::<Vec<_>>();
    let halves = |all: &[u16]| all.iter().flat_map(|one| one.to_be_bytes()).collect::<Vec<_>>();
    // De quatre encres vers trois nombres, avec un coin par mélange.
    let mut table = [&b"mft2\0\0\0\0"[..], &[4, 3, 2, 0]].concat();
    table.extend(words(&[0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x1_0000]));
    table.extend(halves(&[2, 2]));
    table.extend(halves(&[0, 0xFFFF].repeat(4)));
    for corner in 0..16 {
        table.extend(halves(&[if corner % 2 == 1 { 0 } else { 0xFF00 }, 0x8000, 0x8000]));
    }
    table.extend(halves(&[0, 0xFFFF].repeat(3)));

    let size = u32::try_from(table.len()).unwrap();
    let mut all = words(&[144 + size, 0, 0x0240_0000]);
    all.extend(b"prtrCMYKLab ");
    all.extend(halves(&[2026, 1, 1, 0, 0, 0]));
    all.extend(b"acsp");
    all.extend(words(&[0; 7]));
    all.extend(words(&[0xF6D6, 0x1_0000, 0xD32D]));
    all.resize(128, 0);
    all.extend(words(&[1]));
    all.extend(b"A2B0");
    all.extend(words(&[144, size]));
    all.extend(table);
    all
}

/// Lue, une photo d'imprimerie est déjà en rouge, vert et bleu : ses encres ne servent plus.
#[test]
fn a_printed_photo_does_not_turn_black() {
    let mut made = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut made, 100);
    encoder.set_icc_profile(inks()).unwrap();
    let plain = vec![[200, 100, 100]; 64 * 64].concat();
    encoder.write_image(&plain, 64, 64, image::ExtendedColorType::Rgb8).unwrap();
    let light = images::lighten(&made).unwrap();
    let seen = image::load_from_memory(&light.jpeg.unwrap()).unwrap().to_rgba8();
    assert!(near(*seen.get_pixel(30, 30), [200, 100, 100, 255]), "{:?}", seen.get_pixel(30, 30));
}

/// Un iPhone note des couleurs plus vives que celles d'un écran ordinaire.
#[test]
fn colors_stay_the_same() {
    let mut made = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut made, 100);
    let wide = moxcms::ColorProfile::new_display_p3().encode().unwrap();
    encoder.set_icc_profile(wide).unwrap();
    let plain = vec![[200, 100, 100]; 64 * 64].concat();
    encoder.write_image(&plain, 64, 64, image::ExtendedColorType::Rgb8).unwrap();
    let light = images::lighten(&made).unwrap();
    let seen = image::load_from_memory(&light.jpeg.unwrap()).unwrap().to_rgba8();
    let [red, green, ..] = seen.get_pixel(30, 30).0;
    assert!(red > 208 && green < 98, "{red} {green}");
}

#[test]
fn a_received_picture_is_drawn_small() {
    let photo = bytes(&halves(2_000, 1_000, RED, BLUE), Format::Jpeg);
    let Some(Drawn::Still(seen)) = drawn(photo, ImageFormat::Jpeg, 720) else { panic!() };
    assert_eq!(seen.dimensions(), (720, 360));
    assert!(near(*seen.get_pixel(100, 100), RED) && near(*seen.get_pixel(600, 100), BLUE));
}

#[test]
fn a_trapped_picture_is_never_drawn() {
    // 36 millions de points, tous blancs : quelques octets, et de quoi remplir la mémoire.
    let mut huge = Vec::new();
    let white = vec![255; 36_000_000];
    image::codecs::png::PngEncoder::new(&mut huge)
        .write_image(&white, 6_000, 6_000, image::ExtendedColorType::L8)
        .unwrap();
    assert!(drawn(huge, ImageFormat::Png, 720).is_none());
    // Un autre genre d'image que ce qu'il en dit.
    let other = bytes(&halves(100, 100, RED, BLUE), Format::Bmp);
    assert!(drawn(other, ImageFormat::Jpeg, 720).is_none());
    // Deux images d'un point sur un écran de 900 millions, puis une petite et une immense.
    assert!(drawn(moving(&[30_000, 1, 1]), ImageFormat::Gif, 720).is_none());
    assert!(drawn(moving(&[100, 100, 6_000]), ImageFormat::Gif, 720).is_none());
    // Coupée en route.
    let mut cut = bytes(&halves(100, 100, RED, BLUE), Format::Png);
    cut.truncate(cut.len() / 2);
    assert!(drawn(cut, ImageFormat::Png, 720).is_none());
}

#[test]
fn a_trapped_preview_is_ignored() {
    let preview =
        |side| URL_SAFE_NO_PAD.encode(bytes(&halves(side, side, RED, BLUE), Format::Jpeg));
    assert_eq!(images::blurred(&preview(24)).unwrap().dimensions(), (24, 24));
    assert!(images::blurred(&preview(400)).is_none());
    assert!(images::blurred("AAAA").is_none() && images::blurred("").is_none());
    assert!(images::blurred("pas du base64 !").is_none());
}

/// Une image animée se rejoue sans fin, une image à la fois.
#[test]
fn a_moving_picture_starts_over() {
    let Some(Drawn::Moving(moving)) = drawn(moving(&[40, 40, 40]), ImageFormat::Gif, 720) else {
        panic!()
    };
    let mut frames = moving.frames();
    for color in [RED, BLUE, RED, BLUE, RED] {
        let (image, lasts) = frames.next().unwrap();
        assert_eq!((image.dimensions(), lasts.as_millis()), ((40, 40), 100));
        assert!(near(*image.get_pixel(20, 20), color));
    }
}
