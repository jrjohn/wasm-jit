//! Per-primitive cost of the tiny-skia backend (release build).
use std::time::Instant;
use seed_native::domain::color::Rgb8;
use seed_native::repository::{r#impl::TinySkiaDrawHost, DrawHost};
fn main() {
    let mut h = TinySkiaDrawHost::new();
    h.resize(960, 540, 1.0).unwrap();
    h.set_color(Rgb8 { r: 100, g: 150, b: 200 });
    let mut t = |name: &str, f: &mut dyn FnMut(&mut TinySkiaDrawHost)| {
        let s = Instant::now();
        for _ in 0..50 { f(&mut h) }
        println!("{name}: {:.3} ms", s.elapsed().as_secs_f64() * 1000.0 / 50.0);
    };
    t("clear", &mut |h| h.begin_frame());
    t("glow r=160", &mut |h| h.glow(800., 90., 160.));
    t("glow r=8", &mut |h| h.glow(300., 90., 8.));
    t("disc r=30", &mut |h| h.disc(800., 90., 30.));
    t("disc r=1", &mut |h| h.disc(100., 90., 1.));
    t("line 100", &mut |h| h.line(700., 190., 800., 240.));
    t("snapshot", &mut |h| { std::hint::black_box(h.snapshot()); });
}
