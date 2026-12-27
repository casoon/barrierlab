use visual_evidence::*;

fn solid(w: u32, h: u32, px: [u8; 4]) -> RgbaImage {
    RgbaImage::new(w, h, px.repeat((w * h) as usize)).unwrap()
}

fn px(img: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * img.width + x) * 4) as usize;
    img.data[i..i + 4].try_into().unwrap()
}

// ---- crop ----

#[test]
fn crop_centered_with_padding() {
    let img = solid(100, 80, [1, 2, 3, 255]);
    let c = crop_with_padding(img.as_view(), PixelRect::new(40, 30, 20, 10), 5).unwrap();
    assert_eq!((c.image.width, c.image.height), (30, 20));
    assert_eq!(c.source_region, PixelRect::new(35, 25, 30, 20));
    assert_eq!(c.target_in_crop, PixelRect::new(5, 5, 20, 10));
}

#[test]
fn crop_copies_the_right_pixels() {
    let mut img = solid(10, 10, [0, 0, 0, 255]);
    let i = (4 * 10 + 5) * 4;
    img.data[i..i + 4].copy_from_slice(&[9, 8, 7, 255]);
    let c = crop_with_padding(img.as_view(), PixelRect::new(5, 4, 1, 1), 1).unwrap();
    assert_eq!(
        px(&c.image, c.target_in_crop.x, c.target_in_crop.y),
        [9, 8, 7, 255]
    );
}

#[test]
fn crop_clamps_at_corners_and_edges() {
    let img = solid(50, 40, [0; 4]);
    let c = crop_with_padding(img.as_view(), PixelRect::new(0, 0, 10, 10), 4).unwrap();
    assert_eq!(c.source_region, PixelRect::new(0, 0, 14, 14));
    assert_eq!(c.target_in_crop, PixelRect::new(0, 0, 10, 10));

    let c = crop_with_padding(img.as_view(), PixelRect::new(45, 35, 20, 20), 4).unwrap();
    assert_eq!(c.source_region, PixelRect::new(41, 31, 9, 9));
    assert_eq!(c.target_in_crop, PixelRect::new(4, 4, 5, 5));

    let c = crop_with_padding(
        img.as_view(),
        PixelRect::new(u32::MAX - 1, 0, u32::MAX, 5),
        u32::MAX,
    );
    assert!(matches!(c, Err(EvidenceError::RegionOutOfBounds { .. })));
    let c = crop_with_padding(
        img.as_view(),
        PixelRect::new(10, 10, u32::MAX, u32::MAX),
        u32::MAX,
    )
    .unwrap();
    assert_eq!(c.source_region, PixelRect::new(0, 0, 50, 40));
}

#[test]
fn crop_outside_and_empty_are_errors() {
    let img = solid(50, 40, [0; 4]);
    for r in [
        PixelRect::new(50, 0, 5, 5),
        PixelRect::new(0, 40, 5, 5),
        PixelRect::new(99, 99, 1, 1),
    ] {
        assert!(matches!(
            crop_with_padding(img.as_view(), r, 3),
            Err(EvidenceError::RegionOutOfBounds { .. })
        ));
    }
    assert_eq!(
        crop_with_padding(img.as_view(), PixelRect::new(5, 5, 0, 5), 3),
        Err(EvidenceError::EmptyRegion)
    );
}

#[test]
fn crop_rejects_malformed_view() {
    let v = RgbaView {
        width: 4,
        height: 4,
        data: &[0; 3],
    };
    assert!(matches!(
        crop_with_padding(v, PixelRect::new(0, 0, 1, 1), 0),
        Err(EvidenceError::Image(_))
    ));
}

#[test]
fn error_is_std_error_with_display() {
    let e: Box<dyn std::error::Error> = Box::new(EvidenceError::EmptyRegion);
    assert!(!e.to_string().is_empty());
}

// ---- overlay ----

fn ann(rect: PixelRect) -> Annotation {
    Annotation {
        rect,
        stroke: RgbaColor::rgb(255, 0, 0),
        stroke_width: 2,
        fill: None,
        badge_index: None,
    }
}

#[test]
fn frame_sets_border_pixels_only() {
    let bg = [10, 20, 30, 255];
    let src = solid(20, 20, bg);
    let out = render_overlay(src.as_view(), &[ann(PixelRect::new(4, 5, 10, 8))]);
    for y in 0..20 {
        for x in 0..20 {
            let in_rect = (4..14).contains(&x) && (5..13).contains(&y);
            let inner = (6..12).contains(&x) && (7..11).contains(&y);
            let expect = if in_rect && !inner {
                [255, 0, 0, 255]
            } else {
                bg
            };
            assert_eq!(px(&out, x, y), expect, "({x},{y})");
        }
    }
}

#[test]
fn thick_stroke_fills_small_rect() {
    let src = solid(10, 10, [0, 0, 0, 255]);
    let mut a = ann(PixelRect::new(2, 2, 3, 3));
    a.stroke_width = 5;
    let out = render_overlay(src.as_view(), &[a]);
    assert_eq!(px(&out, 3, 3), [255, 0, 0, 255]);
}

#[test]
fn translucent_fill_blends() {
    let src = solid(10, 10, [200, 100, 0, 255]);
    let mut a = ann(PixelRect::new(0, 0, 10, 10));
    a.stroke_width = 0;
    a.fill = Some(RgbaColor::new(0, 0, 255, 128));
    let out = render_overlay(src.as_view(), &[a]);
    // round((0*128 + 200*127)/255) = 100, round(100*127/255) = 50 (49.8), blue 128
    assert_eq!(px(&out, 5, 5), [100, 50, 128, 255]);
}

#[test]
fn blend_over_transparent_keeps_color() {
    let mut img = solid(4, 4, [0; 4]);
    let mut a = ann(PixelRect::new(0, 0, 4, 4));
    a.stroke_width = 0;
    a.fill = Some(RgbaColor::new(10, 20, 30, 100));
    draw_annotations(&mut img, &[a]);
    assert_eq!(px(&img, 1, 1), [10, 20, 30, 100]);
}

#[test]
fn zero_alpha_is_noop() {
    let src = solid(4, 4, [5, 5, 5, 255]);
    let mut a = ann(PixelRect::new(0, 0, 4, 4));
    a.stroke = RgbaColor::new(255, 0, 0, 0);
    let out = render_overlay(src.as_view(), &[a]);
    assert_eq!(out, src);
}

#[test]
fn badge_draws_and_clips_at_edges() {
    let src = solid(30, 30, [255, 255, 255, 255]);
    let mut a = ann(PixelRect::new(1, 1, 20, 20));
    a.badge_index = Some(42);
    let out = render_overlay(src.as_view(), &[a.clone()]);
    assert_ne!(out, src);
    // Badge box background is opaque stroke colour at its corner.
    assert_eq!(px(&out, 1, 1), [255, 0, 0, 255]);

    for (x, y) in [
        (28, 28),
        (29, 0),
        (0, 29),
        (u32::MAX - 3, u32::MAX - 3),
        (0, 0),
    ] {
        a.rect = PixelRect::new(x, y, 5, 5);
        a.badge_index = Some(u32::MAX);
        let _ = render_overlay(src.as_view(), &[a.clone()]);
    }
}

#[test]
fn badge_digit_contrast() {
    let src = solid(30, 30, [0, 0, 0, 255]);
    let mut a = ann(PixelRect::new(0, 0, 20, 20));
    a.stroke = RgbaColor::rgb(255, 255, 0); // bright -> dark digits
    a.badge_index = Some(1);
    let out = render_overlay(src.as_view(), &[a]);
    assert!(out.data.chunks(4).any(|p| p == [0, 0, 0, 255]));
    let mut b = ann(PixelRect::new(0, 0, 20, 20));
    b.stroke = RgbaColor::rgb(0, 0, 128); // dark -> white digits
    b.badge_index = Some(0);
    let out = render_overlay(src.as_view(), &[b]);
    assert!(out.data.chunks(4).any(|p| p == [255, 255, 255, 255]));
}

#[test]
fn rect_outside_image_is_ignored_and_overhang_clipped() {
    let src = solid(10, 10, [0, 0, 0, 255]);
    let out = render_overlay(src.as_view(), &[ann(PixelRect::new(20, 20, 5, 5))]);
    assert_eq!(out, src);
    let out = render_overlay(
        src.as_view(),
        &[ann(PixelRect::new(8, 8, u32::MAX, u32::MAX))],
    );
    assert_eq!(px(&out, 8, 8), [255, 0, 0, 255]);
    assert_eq!(px(&out, 9, 9), [255, 0, 0, 255]);
}

#[test]
fn malformed_image_is_left_alone() {
    let mut img = RgbaImage {
        width: 4,
        height: 4,
        data: vec![0; 3],
    };
    let mut a = ann(PixelRect::new(0, 0, 4, 4));
    a.badge_index = Some(7);
    draw_annotations(&mut img, &[a]);
    dim_outside(&mut img, &[], RgbaColor::new(0, 0, 0, 128));
    assert_eq!(img.data, vec![0; 3]);
}

#[test]
fn dim_outside_keeps_rects() {
    let mut img = solid(10, 10, [200, 200, 200, 255]);
    dim_outside(
        &mut img,
        &[PixelRect::new(2, 2, 3, 3)],
        RgbaColor::new(0, 0, 0, 128),
    );
    assert_eq!(px(&img, 3, 3), [200, 200, 200, 255]);
    assert_eq!(px(&img, 0, 0), [100, 100, 100, 255]);
}

// ---- manifest ----

fn sample_manifest() -> EvidenceManifest {
    let mut m = EvidenceManifest::new((1280, 720), "abc");
    m.captured_at = Some("2026-12-03T10:00:00Z".into());
    m.source_url = Some("https://example.com/".into());
    let mut item = EvidenceItem::new("img-alt:1", PixelRect::new(1, 2, 3, 4));
    item.note = Some("n".into());
    m.items.push(item);
    m.items
        .push(EvidenceItem::new("contrast:2", PixelRect::new(5, 6, 7, 8)));
    m
}

#[test]
fn manifest_json_is_stable_and_roundtrips() {
    let m = sample_manifest();
    let a = m.to_json().unwrap();
    let b = m.to_json().unwrap();
    assert_eq!(a.as_bytes(), b.as_bytes());
    let back = EvidenceManifest::from_json(&a).unwrap();
    assert_eq!(back, m);
    assert_eq!(back.to_json().unwrap().as_bytes(), a.as_bytes());
    assert!(a.starts_with("{\"schema_version\":1,\"captured_at\":"));
    assert!(EvidenceManifest::from_json("{").is_err());
}

#[cfg(feature = "hash")]
mod hashing {
    use super::*;

    #[test]
    fn nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn rgba_hash_covers_dimensions_and_pixels() {
        let a = solid(2, 4, [1, 2, 3, 4]);
        let b = solid(4, 2, [1, 2, 3, 4]);
        assert_eq!(
            sha256_rgba_hex(a.as_view()),
            sha256_rgba_hex(a.clone().as_view())
        );
        assert_ne!(sha256_rgba_hex(a.as_view()), sha256_rgba_hex(b.as_view()));
        let mut c = a.clone();
        c.data[0] ^= 1;
        assert_ne!(sha256_rgba_hex(a.as_view()), sha256_rgba_hex(c.as_view()));
        let mut raw = Vec::new();
        raw.extend_from_slice(&2u32.to_le_bytes());
        raw.extend_from_slice(&4u32.to_le_bytes());
        raw.extend_from_slice(&a.data);
        assert_eq!(sha256_rgba_hex(a.as_view()), sha256_hex(&raw));
    }

    #[test]
    fn builders_fill_hashes() {
        let img = solid(20, 10, [9, 9, 9, 255]);
        let m = EvidenceManifest::from_screenshot(img.as_view());
        assert_eq!(m.viewport, (20, 10));
        assert_eq!(m.screenshot_sha256, sha256_rgba_hex(img.as_view()));
        let r = PixelRect::new(2, 2, 4, 4);
        let crop = crop_with_padding(img.as_view(), r, 1).unwrap();
        let it = EvidenceItem::from_crop("x", r, &crop);
        assert_eq!(it.crop_sha256.unwrap().len(), 64);
    }
}

#[cfg(feature = "png")]
mod png_tests {
    use super::*;

    #[test]
    fn png_roundtrip_preserves_hash() {
        let mut img = solid(16, 12, [30, 60, 90, 255]);
        draw_annotations(&mut img, &[ann(PixelRect::new(2, 2, 8, 6))]);
        let bytes = render_overlay_png(
            solid(16, 12, [30, 60, 90, 255]).as_view(),
            &[ann(PixelRect::new(2, 2, 8, 6))],
        )
        .unwrap();
        assert_eq!(&bytes[..4], &[0x89, b'P', b'N', b'G']);
        let back = pixel_diff::png_codec::decode_png(&bytes).unwrap();
        assert_eq!(back, img);
        #[cfg(feature = "hash")]
        assert_eq!(
            sha256_rgba_hex(back.as_view()),
            sha256_rgba_hex(img.as_view())
        );
        let c = crop_to_png(img.as_view(), PixelRect::new(2, 2, 4, 4), 1).unwrap();
        let cb = pixel_diff::png_codec::decode_png(&c).unwrap();
        assert_eq!((cb.width, cb.height), (6, 6));
        assert!(matches!(
            crop_to_png(img.as_view(), PixelRect::new(99, 0, 1, 1), 0),
            Err(EvidenceError::RegionOutOfBounds { .. })
        ));
    }
}

#[test]
fn no_badge_for_an_empty_rectangle() {
    let mut img = solid(40, 40, [255, 255, 255, 255]);
    let before = img.data.clone();
    for rect in [PixelRect::new(5, 5, 0, 0), PixelRect::new(5, 5, 0, 8)] {
        let a = Annotation {
            badge_index: Some(1),
            ..ann(rect)
        };
        draw_annotations(&mut img, &[a]);
    }
    assert_eq!(img.data, before);
}
