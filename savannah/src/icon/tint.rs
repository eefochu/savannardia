use ardia_theme::savannah::icon::SpaceTint;
use ardia_theme::winter_icon::WinterIconThemeKey;
use ardia_theme::RgbaColor;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ColorType, ImageEncoder};

pub(crate) fn follows_space(id: &str) -> bool {
    matches!(id, "default" | "default-flat")
}

fn artwork(flat: bool, dark: bool) -> &'static [u8] {
    match (flat, dark) {
        (false, false) => include_bytes!("../../icons/default.png"),
        (false, true) => include_bytes!("../../icons/choices/midnight.png"),
        (true, false) => include_bytes!("../../icons/choices/default-flat.png"),
        (true, true) => include_bytes!("../../icons/choices/midnight-flat.png"),
    }
}

pub(crate) fn png(key: WinterIconThemeKey, flat: bool, size: u32) -> Option<Vec<u8>> {
    if size == 0 {
        return None;
    }
    let mut image =
        image::load_from_memory_with_format(artwork(flat, key.dark), image::ImageFormat::Png)
            .ok()?
            .into_rgba8();
    let sun = image::load_from_memory_with_format(
        include_bytes!("../../icons/sun-mask.png"),
        image::ImageFormat::Png,
    )
    .ok()?
    .into_luma8();
    if sun.dimensions() != image.dimensions() {
        return None;
    }
    let tint = SpaceTint::new(key.accent());
    for (pixel, sun) in image.pixels_mut().zip(sun.pixels()) {
        let [r, g, b, alpha] = pixel.0;
        // The sun keeps its own colours in every Space, and a black shadow has none.
        if alpha == 0 || sun[0] == 255 || [r, g, b] == [0; 3] {
            continue;
        }
        let drawn = RgbaColor::rgb8(r, g, b);
        let land = tint.over(drawn).to_u8();
        for (channel, (land, drawn)) in pixel.0[..3].iter_mut().zip(land.into_iter().zip([r, g, b])) {
            let kept = f32::from(sun[0]) / 255.0;
            *channel = (f32::from(land) + (f32::from(drawn) - f32::from(land)) * kept).round() as u8;
        }
    }
    let resized = crate::app_icon_theme::shrink_premultiplied(&image, size);
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive)
        .write_image(resized.as_raw(), size, size, ColorType::Rgba8.into())
        .ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_styles_follow_the_space_without_losing_their_artwork() {
        for dark in [false, true] {
            let blue = WinterIconThemeKey::from_rgba(RgbaColor::hex(0x007aff), dark);
            let green = WinterIconThemeKey::from_rgba(RgbaColor::hex(0x34c759), dark);
            let decode = |bytes: &[u8]| image::load_from_memory(bytes).unwrap().into_rgba8();
            let tinted = |key, flat| decode(&png(key, flat, 512).unwrap());
            assert_ne!(tinted(blue, false), tinted(blue, true));
            for flat in [false, true] {
                let original = decode(artwork(flat, dark));
                let blue_art = tinted(blue, flat);
                let green_art = tinted(green, flat);
                assert_ne!(blue_art.get_pixel(256, 120), green_art.get_pixel(256, 120));
                for y in [160, 280] {
                    for art in [&blue_art, &green_art] {
                        assert_eq!(original.get_pixel(256, y), art.get_pixel(256, y), "the sun keeps its colours");
                    }
                }
                let lightness = |[r, g, b, _]: [u8; 4]| RgbaColor::rgb8(r, g, b).to_oklab().l;
                for (before, after) in original.pixels().zip(blue_art.pixels()) {
                    assert_eq!(before[3], after[3]);
                    if before[3] == 255 {
                        assert!((lightness(before.0) - lightness(after.0)).abs() < 0.03);
                    }
                }
            }
        }
    }
}
