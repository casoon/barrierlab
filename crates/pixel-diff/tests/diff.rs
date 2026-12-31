use pixel_diff::{
    DiffOptions, PixelError, PixelRect, RgbaImage, RgbaView, diff, ssim, ssim_ignoring,
};

fn solid(w: u32, h: u32, px: [u8; 4]) -> RgbaImage {
    let data = px
        .iter()
        .copied()
        .cycle()
        .take(w as usize * h as usize * 4)
        .collect();
    RgbaImage::new(w, h, data).unwrap()
}

fn set(img: &mut RgbaImage, x: u32, y: u32, px: [u8; 4]) {
    let i = (y as usize * img.width as usize + x as usize) * 4;
    img.data[i..i + 4].copy_from_slice(&px);
}

fn block(img: &mut RgbaImage, r: PixelRect, px: [u8; 4]) {
    for y in r.y..r.y + r.height {
        for x in r.x..r.x + r.width {
            set(img, x, y, px);
        }
    }
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

fn run(a: &RgbaImage, b: &RgbaImage, o: &DiffOptions) -> pixel_diff::DiffResult {
    diff(a.as_view(), b.as_view(), o).unwrap()
}

#[test]
fn identical_images() {
    let a = solid(20, 12, [10, 20, 30, 255]);
    let o = DiffOptions {
        compute_ssim: true,
        ..Default::default()
    };
    let r = run(&a, &a.clone(), &o);
    assert_eq!(r.diff_pixels, 0);
    assert_eq!(r.diff_ratio, 0.0);
    assert_eq!(r.ssim, Some(1.0));
    assert!(r.clusters.is_empty());
    assert!(r.diff_image.is_none());
}

#[test]
fn black_vs_white() {
    let (a, b) = (solid(16, 16, BLACK), solid(16, 16, WHITE));
    let o = DiffOptions {
        compute_ssim: true,
        ..Default::default()
    };
    let r = run(&a, &b, &o);
    assert_eq!(r.diff_pixels, 256);
    assert_eq!(r.diff_ratio, 1.0);
    assert!(r.ssim.unwrap() < 0.01);
}

#[test]
fn single_pixel_and_cluster() {
    let a = solid(10, 10, WHITE);
    let mut b = a.clone();
    set(&mut b, 4, 7, BLACK);
    let o = DiffOptions {
        cluster_distance: Some(8),
        ..Default::default()
    };
    let r = run(&a, &b, &o);
    assert_eq!(r.diff_pixels, 1);
    assert_eq!(r.clusters, vec![PixelRect::new(4, 7, 1, 1)]);
}

#[test]
fn clusters_split_and_merge() {
    let a = solid(40, 40, WHITE);
    let mut b = a.clone();
    block(&mut b, PixelRect::new(2, 2, 3, 3), BLACK);
    block(&mut b, PixelRect::new(30, 30, 4, 2), BLACK);
    let mut o = DiffOptions {
        cluster_distance: Some(4),
        ..Default::default()
    };
    let r = run(&a, &b, &o);
    assert_eq!(
        r.clusters,
        vec![PixelRect::new(2, 2, 3, 3), PixelRect::new(30, 30, 4, 2)]
    );
    o.cluster_distance = Some(100);
    let r = run(&a, &b, &o);
    assert_eq!(r.clusters, vec![PixelRect::new(2, 2, 32, 30)]);
}

#[test]
fn clusters_sorted_by_y_then_x_and_large_area_is_iterative() {
    let a = solid(400, 400, WHITE);
    let mut b = a.clone();
    block(&mut b, PixelRect::new(300, 10, 2, 2), BLACK);
    block(&mut b, PixelRect::new(10, 10, 2, 2), BLACK);
    block(&mut b, PixelRect::new(0, 200, 400, 200), BLACK);
    let o = DiffOptions {
        cluster_distance: Some(1),
        ..Default::default()
    };
    let r = run(&a, &b, &o);
    assert_eq!(
        r.clusters,
        vec![
            PixelRect::new(10, 10, 2, 2),
            PixelRect::new(300, 10, 2, 2),
            PixelRect::new(0, 200, 400, 200)
        ]
    );
}

#[test]
fn ignore_region_hides_change() {
    let a = solid(10, 10, WHITE);
    let mut b = a.clone();
    block(&mut b, PixelRect::new(2, 2, 3, 3), BLACK);
    let o = DiffOptions {
        // second region overlaps the first and exceeds the image
        ignore_regions: vec![PixelRect::new(0, 0, 5, 5), PixelRect::new(4, 4, 100, 100)],
        emit_diff_image: true,
        ..Default::default()
    };
    let r = run(&a, &b, &o);
    assert_eq!(r.diff_pixels, 0);
    assert_eq!(r.ignored_pixels, 25 + 36 - 1);
    assert_eq!(r.diff_ratio, 0.0);
    assert_eq!(&r.diff_image.unwrap().data[0..4], &o.mask_color);
}

#[test]
fn everything_ignored_has_zero_ratio() {
    let (a, b) = (solid(4, 4, BLACK), solid(4, 4, WHITE));
    let o = DiffOptions {
        ignore_regions: vec![PixelRect::new(0, 0, 4, 4)],
        ..Default::default()
    };
    let r = run(&a, &b, &o);
    assert_eq!(
        (r.diff_pixels, r.ignored_pixels, r.diff_ratio),
        (0, 16, 0.0)
    );
}

#[test]
fn anti_aliased_edge_is_detected() {
    // Vertical black|white edge with a grey edge column that is shifted in `b`.
    let col = |g: u8| {
        let mut img = solid(5, 5, WHITE);
        for y in 0..5 {
            for x in 0..5 {
                let v = match x {
                    0 | 1 => 0,
                    2 => g,
                    _ => 255,
                };
                set(&mut img, x, y, [v, v, v, 255]);
            }
        }
        img
    };
    let (a, b) = (col(128), col(100));
    let r = run(
        &a,
        &b,
        &DiffOptions {
            include_aa: false,
            ..Default::default()
        },
    );
    assert_eq!((r.diff_pixels, r.aa_pixels), (0, 5));
    let r = run(
        &a,
        &b,
        &DiffOptions {
            include_aa: true,
            ..Default::default()
        },
    );
    assert_eq!((r.diff_pixels, r.aa_pixels), (5, 0));
}

#[test]
fn transparent_pixels_do_not_differ() {
    let (a, b) = (solid(4, 4, [255, 0, 0, 0]), solid(4, 4, [0, 255, 0, 0]));
    assert_eq!(run(&a, &b, &DiffOptions::default()).diff_pixels, 0);
}

#[test]
fn threshold_controls_sensitivity() {
    let (a, b) = (
        solid(3, 3, [100, 100, 100, 255]),
        solid(3, 3, [110, 100, 100, 255]),
    );
    let strict = DiffOptions {
        threshold: 0.0,
        ..Default::default()
    };
    assert_eq!(run(&a, &b, &strict).diff_pixels, 9);
    assert_eq!(run(&a, &b, &DiffOptions::default()).diff_pixels, 0);
}

#[test]
fn diff_image_colors() {
    let a = solid(3, 1, WHITE);
    let mut b = a.clone();
    set(&mut b, 1, 0, BLACK);
    let o = DiffOptions {
        emit_diff_image: true,
        ..Default::default()
    };
    let img = run(&a, &b, &o).diff_image.unwrap();
    assert_eq!(&img.data[4..8], &o.diff_color);
    assert_eq!(img.data[3], 255);
    assert_eq!(&img.data[0..4], &[255, 255, 255, 255]); // dimmed white stays white
}

#[test]
fn ssim_detects_structure_change() {
    let a = solid(32, 32, [128, 128, 128, 255]);
    let mut b = a.clone();
    block(&mut b, PixelRect::new(8, 8, 8, 8), WHITE);
    let s = ssim(a.as_view(), b.as_view()).unwrap();
    assert!(s > 0.0 && s < 1.0, "{s}");
    // tiny images use a single window
    let t = ssim(solid(3, 2, BLACK).as_view(), solid(3, 2, WHITE).as_view()).unwrap();
    assert!(t < 0.01);
}

#[test]
fn errors() {
    let a = solid(2, 2, WHITE);
    let b = solid(3, 2, WHITE);
    assert_eq!(
        diff(a.as_view(), b.as_view(), &DiffOptions::default()).unwrap_err(),
        PixelError::DimensionMismatch {
            a: (2, 2),
            b: (3, 2)
        }
    );
    assert_eq!(
        ssim(a.as_view(), b.as_view()).unwrap_err(),
        PixelError::DimensionMismatch {
            a: (2, 2),
            b: (3, 2)
        }
    );
    assert_eq!(
        RgbaView::new(0, 4, &[]).unwrap_err(),
        PixelError::EmptyImage
    );
    assert_eq!(
        RgbaImage::new(4, 0, vec![]).unwrap_err(),
        PixelError::EmptyImage
    );
    assert_eq!(
        RgbaView::new(2, 2, &[0; 15]).unwrap_err(),
        PixelError::BufferLengthMismatch {
            expected: 16,
            actual: 15
        }
    );
    assert!(matches!(
        RgbaView::new(u32::MAX, u32::MAX, &[]).unwrap_err(),
        PixelError::DimensionOverflow { .. }
    ));
    for t in [f64::NAN, -0.1, 1.5] {
        let o = DiffOptions {
            threshold: t,
            ..Default::default()
        };
        assert!(matches!(
            diff(a.as_view(), a.as_view(), &o),
            Err(PixelError::InvalidThreshold(_))
        ));
    }
    // hand-built, inconsistent view is an error, not a panic
    let bad = RgbaView {
        width: 10,
        height: 10,
        data: &[0; 4],
    };
    assert!(diff(bad, bad, &DiffOptions::default()).is_err());
    assert!(PixelError::EmptyImage.to_string().contains("zero"));
}

#[cfg(feature = "serde")]
#[test]
fn serde_roundtrip() {
    let r = PixelRect::new(1, 2, 3, 4);
    let s = serde_json::to_string(&r).unwrap();
    assert_eq!(serde_json::from_str::<PixelRect>(&s).unwrap(), r);
    let o: DiffOptions = serde_json::from_str(r#"{"threshold":0.2}"#).unwrap();
    assert_eq!(o.threshold, 0.2);
    assert!(!o.include_aa);
}

#[test]
fn nan_background_alpha_is_rejected() {
    let a = solid(2, 2, WHITE);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 1.01] {
        let opts = DiffOptions {
            background_alpha: bad,
            ..DiffOptions::default()
        };
        assert_eq!(
            diff(a.as_view(), a.as_view(), &opts).unwrap_err(),
            PixelError::InvalidBackgroundAlpha,
            "background_alpha = {bad}"
        );
    }
}

#[test]
fn diff_ssim_respects_ignore_regions() {
    let a = solid(64, 32, WHITE);
    let mut b = a.clone();
    // Timestamp banner at the top differs completely, rest is identical.
    block(&mut b, PixelRect::new(0, 0, 64, 8), BLACK);

    let unmasked = run(
        &a,
        &b,
        &DiffOptions {
            compute_ssim: true,
            ..Default::default()
        },
    );
    assert!(unmasked.ssim.unwrap() < 0.85);

    let masked = run(
        &a,
        &b,
        &DiffOptions {
            compute_ssim: true,
            ignore_regions: vec![PixelRect::new(0, 0, 64, 8)],
            ..Default::default()
        },
    );
    assert_eq!(masked.diff_pixels, 0);
    assert_eq!(masked.ssim, Some(1.0));

    let all_masked = run(
        &a,
        &b,
        &DiffOptions {
            compute_ssim: true,
            ignore_regions: vec![PixelRect::new(0, 0, 64, 32)],
            ..Default::default()
        },
    );
    assert_eq!(all_masked.ssim, None);
}

#[test]
fn ssim_ignoring_leaves_masked_pixels_out_of_the_mean() {
    let a = solid(32, 32, WHITE);
    let mut b = a.clone();
    block(&mut b, PixelRect::new(0, 0, 9, 9), BLACK);
    let with = |regions: &[PixelRect]| ssim_ignoring(a.as_view(), b.as_view(), regions).unwrap();

    assert_eq!(with(&[]), Some(ssim(a.as_view(), b.as_view()).unwrap()));
    // The mask cuts through windows; their other pixels are identical.
    assert_eq!(with(&[PixelRect::new(0, 0, 9, 9)]), Some(1.0));
    // Ignoring identical pixels must not raise the score.
    assert!(with(&[PixelRect::new(0, 16, 32, 16)]) < with(&[]));
    assert_eq!(with(&[PixelRect::new(0, 0, 32, 32)]), None);
}
