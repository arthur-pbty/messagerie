//! Les photos : allégées avant l'envoi, et dessinées sans jamais faire confiance à l'ami.

use std::{
    io::{BufRead, Cursor, Read, Seek, SeekFrom},
    sync::Arc,
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use gtk::{gdk_pixbuf::PixbufLoader, prelude::*};
use image::{
    AnimationDecoder, DynamicImage, Frames, ImageDecoder, ImageFormat as Format, ImageReader,
    RgbaImage,
    codecs::{gif::GifDecoder, jpeg::JpegEncoder},
    imageops::{self, FilterType},
};
use messagerie_app::{FileKind, ImageFormat};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};

/// Le côté le plus long d'une photo envoyée.
pub const LARGEST_SIDE: u32 = 2_560;
const QUALITY: u8 = 85;
const THUMBNAIL_SIDE: u32 = 256;

/// Au-delà, une app trafiquée veut remplir la mémoire.
const MOST_POINTS: u64 = 24_000_000;
/// Au-delà, elle remplirait la mémoire : elle s'enregistre.
const HEAVIEST: u64 = 40 * 1024 * 1024;
/// Au-delà, chaque image serait trop longue à dessiner : elle ne bouge pas.
const MOST_MOVING_POINTS: u64 = 2_100_000;

/// Quelques couleurs floues, le temps que l'image arrive.
const PREVIEW_SIDE: u32 = 24;
const PREVIEW_QUALITY: u8 = 60;
const LARGEST_PREVIEW_SIDE: u32 = 64;

/// Une photo prête à partir.
pub struct Light {
    pub kind: FileKind,
    /// `None` : elle part telle quelle.
    pub jpeg: Option<Vec<u8>>,
    /// Une petite image, en JPEG.
    pub thumbnail: Vec<u8>,
}

/// Redessine une photo, allégée et à l'endroit : ce que l'appareil y avait noté, comme le
/// lieu, n'y est plus. Un GIF reste tel quel, pour rester animé. `None` : cet ordinateur ne
/// sait pas la lire.
pub fn lighten(photo: &[u8]) -> Option<Light> {
    let format = image::guess_format(photo).ok();
    let ours =
        format.and_then(|format| read(reader(Cursor::new(photo), format).into_decoder().ok()?));
    let whole = ours.or_else(|| by_system(photo))?;
    let large = within(&whole, LARGEST_SIDE);
    let small = within(&whole, THUMBNAIL_SIDE);
    let preview = URL_SAFE_NO_PAD.encode(jpeg(&within(&small, PREVIEW_SIDE), PREVIEW_QUALITY)?);
    let moves = format == Some(Format::Gif);
    let shown = if moves { &whole } else { &large };
    let kind = FileKind::Image {
        format: if moves { ImageFormat::Gif } else { ImageFormat::Jpeg },
        width: shown.width(),
        height: shown.height(),
        preview,
    };
    let light = if moves { None } else { Some(jpeg(&large, QUALITY)?) };
    Some(Light { kind, jpeg: light, thumbnail: jpeg(&small, QUALITY)? })
}

fn reader<R: BufRead + Seek>(from: R, format: Format) -> ImageReader<R> {
    // Il refuse de lui-même ce qui prendrait trop de mémoire.
    ImageReader::with_format(from, format)
}

/// L'image à l'endroit, dans les couleurs d'un écran ordinaire. Ses couleurs sont déjà
/// mêlées à sa transparence.
fn read(mut decoder: impl ImageDecoder) -> Option<RgbaImage> {
    let orientation = decoder.orientation().ok()?;
    let colors = decoder.icc_profile().ok().flatten();
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    let mut points = image.into_rgba8();
    if let Some(colors) = colors {
        points = ordinary(points, &colors);
    }
    for point in points.pixels_mut() {
        let [red, green, blue, seen] = point.0;
        if seen < 255 {
            let mixed = |part| (u16::from(part) * u16::from(seen) / 255) as u8;
            point.0 = [mixed(red), mixed(green), mixed(blue), seen];
        }
    }
    Some(points)
}

/// Les photos des iPhone, entre autres, si le système sait les lire. Seulement les nôtres.
fn by_system(photo: &[u8]) -> Option<RgbaImage> {
    let loader = PixbufLoader::new();
    let written = loader.write(photo);
    // Toujours fermé, même après un échec.
    loader.close().ok()?;
    written.ok()?;
    let image = loader.pixbuf()?;
    let image = image.apply_embedded_orientation().unwrap_or(image);
    let (width, height) = (image.width() as u32, image.height() as u32);
    let (bytes, line) = (image.read_pixel_bytes(), image.rowstride() as usize);
    let channels = image.n_channels() as usize;
    Some(RgbaImage::from_fn(width, height, |x, y| {
        let at = y as usize * line + x as usize * channels;
        let seen = if channels == 4 { bytes[at + 3] } else { 255 };
        let mixed = |part| (u16::from(bytes[at + part]) * u16::from(seen) / 255) as u8;
        image::Rgba([mixed(0), mixed(1), mixed(2), seen])
    }))
}

/// Ses couleurs, comme les montre un écran ordinaire. Un réglage illisible est ignoré.
fn ordinary(image: RgbaImage, colors: &[u8]) -> RgbaImage {
    let Ok(from) = ColorProfile::new_from_slice(colors) else { return image };
    // Celles d'une imprimerie : lue, l'image est déjà en rouge, vert et bleu.
    if from.color_space != DataColorSpace::Rgb {
        return image;
    }
    let change = {
        let to = ColorProfile::new_srgb();
        from.create_transform_8bit(Layout::Rgba, &to, Layout::Rgba, TransformOptions::default())
    };
    let mut changed = RgbaImage::new(image.width(), image.height());
    match change.and_then(|change| change.transform(&image, &mut changed)) {
        Ok(()) => changed,
        Err(_) => image,
    }
}

/// De `side` points de côté au plus.
fn within(image: &RgbaImage, side: u32) -> RgbaImage {
    let (width, height) = image.dimensions();
    let scale = f64::from(side) / f64::from(width.max(height));
    if scale >= 1. {
        return image.clone();
    }
    let scaled = |length| ((f64::from(length) * scale).round() as u32).max(1);
    imageops::resize(image, scaled(width), scaled(height), FilterType::Triangle)
}

fn jpeg(image: &RgbaImage, quality: u8) -> Option<Vec<u8>> {
    // Un JPEG n'est jamais transparent : sans fond blanc, il serait noir.
    let white = image.pixels().flat_map(|point| {
        let [red, green, blue, seen] = point.0;
        [red, green, blue].map(|part| part.saturating_add(255 - seen))
    });
    let white: Vec<u8> = white.collect();
    let (width, height) = image.dimensions();
    let mut made = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut made, quality);
    encoder.encode(&white, width, height, image::ExtendedColorType::Rgb8).ok()?;
    Some(made)
}

/// L'aperçu reçu. `None` : piégé ou abîmé.
pub fn blurred(preview: &str) -> Option<RgbaImage> {
    let bytes = URL_SAFE_NO_PAD.decode(preview).ok()?;
    let decoder = reader(Cursor::new(bytes), Format::Jpeg).into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if width.max(height) > LARGEST_PREVIEW_SIDE { None } else { read(decoder) }
}

/// Une image prête à être montrée.
pub enum Drawn {
    Still(RgbaImage),
    Moving(Moving),
}

/// Dessine une image reçue, de `side` points de côté au plus. `None` : piégée, abîmée, ou
/// d'un autre genre que ce qu'en dit l'ami.
pub fn drawn(mut from: impl BufRead + Seek, format: ImageFormat, side: u32) -> Option<Drawn> {
    if from.seek(SeekFrom::End(0)).ok()? > HEAVIEST {
        return None;
    }
    from.rewind().ok()?;
    let format = match format {
        ImageFormat::Jpeg => Format::Jpeg,
        ImageFormat::Png => Format::Png,
        ImageFormat::Gif => Format::Gif,
        ImageFormat::Webp => Format::WebP,
    };
    if format == Format::Gif {
        let mut bytes = Vec::new();
        from.take(HEAVIEST).read_to_end(&mut bytes).ok()?;
        return gif(bytes.into(), side);
    }
    let decoder = reader(from, format).into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if points(width, height) > MOST_POINTS {
        return None;
    }
    Some(Drawn::Still(within(&read(decoder)?, side)))
}

fn points(width: u32, height: u32) -> u64 {
    u64::from(width) * u64::from(height)
}

fn gif(bytes: Arc<[u8]>, side: u32) -> Option<Drawn> {
    let (most, count) = measured(&bytes)?;
    if most > MOST_POINTS {
        return None;
    }
    if count > 1 && most <= MOST_MOVING_POINTS {
        let moving = Moving(bytes);
        return moving.frames().next().map(|_| Drawn::Moving(moving));
    }
    let first = read(reader(Cursor::new(bytes), Format::Gif).into_decoder().ok()?)?;
    Some(Drawn::Still(within(&first, side)))
}

/// Les points de la plus grande de ses images, et leur nombre. Une image animée en a
/// plusieurs, posées sur un écran qui a sa propre taille.
fn measured(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut options = gif::DecodeOptions::new();
    options.skip_frame_decoding(true);
    let mut all = options.read_info(bytes).ok()?;
    let mut most = points(all.width().into(), all.height().into());
    let mut count = 0;
    // Abîmée plus loin, elle s'arrête là.
    while let Ok(Some(one)) = all.next_frame_info() {
        most = most.max(points(one.width.into(), one.height.into()));
        count += 1;
    }
    Some((most, count))
}

/// Une image animée. Une seule de ses images est en mémoire à la fois.
#[derive(Clone)]
pub struct Moving(Arc<[u8]>);

impl Moving {
    /// Chaque image et sa durée, sans fin.
    pub fn frames(&self) -> impl Iterator<Item = (RgbaImage, Duration)> + 'static {
        let bytes = self.0.clone();
        let start = move || -> Option<Frames<'static>> {
            Some(GifDecoder::new(Cursor::new(bytes.clone())).ok()?.into_frames())
        };
        let mut now = start();
        std::iter::from_fn(move || {
            let next = now.as_mut()?.next().and_then(Result::ok);
            let frame = match next {
                Some(frame) => frame,
                None => {
                    now = start();
                    now.as_mut()?.next()?.ok()?
                }
            };
            let lasts = Duration::from(frame.delay());
            // Comme les navigateurs : trop court, ce n'est pas un choix.
            let lasts = if lasts.as_millis() <= 10 { Duration::from_millis(100) } else { lasts };
            Some((frame.into_buffer(), lasts))
        })
    }
}
