//! Un nouvel appareil montre un QR code, et un autre le lit avec sa caméra.
#![allow(clippy::unwrap_used, reason = "un essai qui échoue ici doit le dire")]

mod support;

use messagerie_app::{new_device_name, qr, scan};
use support::{PASSWORD, Server, code};
use tempfile::TempDir;

const WIDTH: usize = 640;
const HEIGHT: usize = 480;
/// Une caméra ajoute souvent des octets au bout de chaque ligne.
const STRIDE: usize = 704;

/// Ce que la caméra voit d'un écran : penché, gris, et plus sombre d'un côté.
fn seen(squares: &[Vec<bool>], degrees: f32) -> Vec<u8> {
    let side = squares.len() as f32 + 8.0;
    let scale = HEIGHT as f32 * 0.75 / side;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut picture = vec![0; STRIDE * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (dx, dy) = (x as f32 - WIDTH as f32 / 2.0, y as f32 - HEIGHT as f32 / 2.0);
            let column = (dx * cos + dy * sin) / scale + side / 2.0 - 4.0;
            let row = (dy * cos - dx * sin) / scale + side / 2.0 - 4.0;
            let inside = (-4.0..side - 4.0).contains(&column) && (-4.0..side - 4.0).contains(&row);
            let square = squares.get(row.floor() as usize).filter(|_| row >= 0.0);
            let square = square.and_then(|row| row.get(column.floor() as usize));
            let black = column >= 0.0 && square.copied().unwrap_or(false);
            let light = if !inside {
                90.0
            } else if black {
                50.0
            } else {
                200.0
            };
            let shade = 1.0 - 0.4 * x as f32 / WIDTH as f32;
            picture[y * STRIDE + x] = (light * shade) as u8 + (x * 7 + y * 13) as u8 % 9;
        }
    }
    picture
}

fn read(squares: &[Vec<bool>], degrees: f32) -> Option<String> {
    scan(seen(squares, degrees), WIDTH as u32, HEIGHT as u32, STRIDE as u32)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_enters_by_showing_its_code() {
    let server = Server::start().await;
    let (phone, _dir) = server.person("Léa").await;
    let dir = TempDir::new().unwrap();
    let laptop = server.open(dir.path()).await;
    let arrival = laptop.engine.arrive().await.unwrap();
    assert!(laptop.engine.collect(arrival.clone()).await.unwrap().is_none());

    for degrees in [0.0, 12.0, 90.0, 200.0] {
        let text = read(&arrival.code(), degrees);
        assert_eq!(text.and_then(new_device_name).as_deref(), Some("Essai"), "à {degrees}°");
    }
    let text = read(&arrival.code(), 5.0).unwrap();
    let refused = phone.engine.welcome(text.clone(), "pas le bon mot".into()).await;
    assert_eq!(code(refused), "invalid_credentials");
    phone.engine.welcome(text.clone(), PASSWORD.into()).await.unwrap();
    assert_eq!(code(phone.engine.welcome(text, PASSWORD.into()).await), "expired");

    let account = laptop.engine.collect(arrival).await.unwrap().unwrap();
    assert_eq!(Some(&account), phone.engine.account().await.as_ref());
    laptop.engine.set_active(true);
    laptop.until(|news| news.online && news.account.is_some()).await;
    assert_eq!(phone.engine.devices().await.unwrap().len(), 2);
}

#[test]
fn another_code_is_read_but_is_not_a_device() {
    let link = "https://messagerie.arthurp.fr/#ami/AAAAAAAAAAAAAAAAAAAAAA";
    assert_eq!(read(&qr(link), 0.0).as_deref(), Some(link));
    assert!(new_device_name(link.to_owned()).is_none());
}

#[test]
fn a_picture_without_a_code_is_nothing() {
    assert!(read(&[], 0.0).is_none());
    let noise = |seed: usize| (0..STRIDE * HEIGHT).map(move |at| (at * (at / 7 + seed)) as u8);
    for seed in 0..20 {
        let picture = noise(seed).collect();
        assert!(scan(picture, WIDTH as u32, HEIGHT as u32, STRIDE as u32).is_none());
    }
    for (width, height, stride) in
        [(0, 0, 0), (640, 480, 639), (640, 481, 640), (u32::MAX, u32::MAX, u32::MAX)]
    {
        assert!(scan(vec![0; 640 * 480], width, height, stride).is_none());
    }
}
