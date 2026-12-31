use std::hint::black_box;
use std::time::Instant;

use pixel_diff::{DiffOptions, RgbaImage, diff};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;

fn base_image() -> RgbaImage {
    let mut data = vec![0_u8; WIDTH as usize * HEIGHT as usize * 4];
    for y in 0..HEIGHT as usize {
        for x in 0..WIDTH as usize {
            let i = (y * WIDTH as usize + x) * 4;
            data[i] = ((x * 3 + y) & 0xff) as u8;
            data[i + 1] = ((x + y * 5) & 0xff) as u8;
            data[i + 2] = (((x * 7) ^ (y * 11)) & 0xff) as u8;
            data[i + 3] = 255;
        }
    }
    RgbaImage::new(WIDTH, HEIGHT, data).unwrap()
}

fn changed_1_percent(base: &RgbaImage) -> RgbaImage {
    let mut img = base.clone();
    // 192x108 = 20,736 pixels = 1.0% of 1920x1080.
    for y in 200..308usize {
        for x in 400..592usize {
            let i = (y * WIDTH as usize + x) * 4;
            img.data[i] = img.data[i].wrapping_add(120);
            img.data[i + 1] = img.data[i + 1].wrapping_sub(90);
            img.data[i + 2] ^= 0xff;
        }
    }
    img
}

fn changed_100_percent(base: &RgbaImage) -> RgbaImage {
    let mut img = base.clone();
    for px in img.data.as_chunks_mut::<4>().0 {
        px[0] = 255 - px[0];
        px[1] = 255 - px[1];
        px[2] = 255 - px[2];
    }
    img
}

fn measure(label: &str, iters: u32, mut f: impl FnMut()) {
    // Warmup
    f();
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    let per_iter_ms = elapsed.as_secs_f64() * 1000.0 / f64::from(iters);
    println!("{label:<42} {per_iter_ms:>8.3} ms/iter ({iters} iters)");
}

fn main() {
    let a = base_image();
    let identical = a.clone();
    let pct1 = changed_1_percent(&a);
    let pct100 = changed_100_percent(&a);

    let basic = DiffOptions::default();
    let full = DiffOptions {
        compute_ssim: true,
        cluster_distance: Some(8),
        ..DiffOptions::default()
    };

    println!("pixel-diff 1080p ({WIDTH}x{HEIGHT}) benchmark:");
    measure("1080p identical (diff only)", 50, || {
        black_box(
            diff(
                black_box(a.as_view()),
                black_box(identical.as_view()),
                &basic,
            )
            .unwrap(),
        );
    });
    measure("1080p identical (SSIM + cluster=8)", 50, || {
        black_box(
            diff(
                black_box(a.as_view()),
                black_box(identical.as_view()),
                &full,
            )
            .unwrap(),
        );
    });
    measure("1080p 1% changed (diff only)", 20, || {
        black_box(diff(black_box(a.as_view()), black_box(pct1.as_view()), &basic).unwrap());
    });
    measure("1080p 1% changed (SSIM + cluster=8)", 15, || {
        black_box(diff(black_box(a.as_view()), black_box(pct1.as_view()), &full).unwrap());
    });
    measure("1080p 100% changed (diff only)", 8, || {
        black_box(diff(black_box(a.as_view()), black_box(pct100.as_view()), &basic).unwrap());
    });
    measure("1080p 100% changed (SSIM + cluster=8)", 8, || {
        black_box(diff(black_box(a.as_view()), black_box(pct100.as_view()), &full).unwrap());
    });
}
