//! OBAD-CAM application mark: a chamfered machined ring in four segments around an open bore,
//! shared by the desktop window, packaging and the CLI. The artwork is original to OBAD-CAM; it
//! replaces the upstream SolidCraft mark so no protected brand material ships in this product.
//!
//! Geometry and colours are supplied here without reading application environment variables.

/// Render the application mark as row-major, straight-alpha RGBA pixels.
///
/// The mark is a chamfered outer ring with a round bore, cut into four segments by narrow
/// radial slots. Everything outside the ring, the bore and the slots is transparent.
///
/// Returns an error unless `size` is in `1..=2048`; the image is `size` pixels square.
pub fn rgba(size: usize) -> Result<Vec<u8>, String> {
    if !(1..=2048).contains(&size) {
        return Err("icon size must be 1..=2048".into());
    }
    let ss = if size > 512 { 2 } else { 4 };
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (mut r, mut g, mut b, mut covered) = (0u32, 0u32, 0u32, 0u32);
            for j in 0..ss {
                for i in 0..ss {
                    let px = (x as f32 + (i as f32 + 0.5) / ss as f32) / size as f32 * 2.0 - 1.0;
                    let py = (y as f32 + (j as f32 + 0.5) / ss as f32) / size as f32 * 2.0 - 1.0;
                    if let Some([cr, cg, cb]) = sample(px, py) {
                        r += u32::from(cr);
                        g += u32::from(cg);
                        b += u32::from(cb);
                        covered += 1;
                    }
                }
            }
            let total = (ss * ss) as u32;
            if covered == 0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let alpha = (255 * covered / total) as u8;
                rgba.extend_from_slice(&[(r / covered) as u8, (g / covered) as u8, (b / covered) as u8, alpha]);
            }
        }
    }
    Ok(rgba)
}

/// The mark at one sample in `-1..=1` square coordinates: the face colour, or `None` outside.
fn sample(x: f32, y: f32) -> Option<[u8; 3]> {
    let outer = 0.9;
    let chamfer = 1.55 * outer;
    let bore = 0.34;
    let slot = 0.085;
    let radius = (x * x + y * y).sqrt();
    if x.abs() > outer || y.abs() > outer || x.abs() + y.abs() > chamfer {
        return None;
    }
    if radius < bore || x.abs() < slot || y.abs() < slot {
        return None;
    }
    // A quiet vertical gradient: OBAD-CAM cyan at the top to a machined blue at the bottom.
    let t = ((y + 1.0) * 0.5).clamp(0.0, 1.0);
    let mix = |top: f32, bottom: f32| (top + (bottom - top) * t).round() as u8;
    Some([mix(55.0, 20.0), mix(221.0, 83.0), mix(232.0, 177.0)])
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_mark_has_transparency_and_original_colors_at_window_and_package_sizes() {
        for size in [16, 24, 32, 48, 64, 128, 256] {
            let pixels = super::rgba(size).expect("valid size");
            assert_eq!(pixels.len(), size * size * 4);
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 255 && p[2] > p[0]));
        }
        assert!(super::rgba(0).is_err());
        assert!(super::rgba(2049).is_err());
    }

    /// Borderless: no white edges, a see-through bore and slots, and opaque segments between.
    #[test]
    fn shared_mark_is_borderless_and_opens_in_the_middle() {
        let size = 256;
        let pixels = super::rgba(size).expect("valid size");
        let px = |x: usize, y: usize| pixels.as_chunks::<4>().0[y * size + x];
        assert_eq!(px(size / 2, size / 2)[3], 0, "the bore is transparent");
        assert_eq!(px(size / 2, size / 2 + 30)[3], 0, "the vertical slot is transparent");
        assert!(px(size / 2 - 60, size / 2 - 60)[3] == 255, "a segment is opaque");
        assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0 || p[0] < 200), "no white edges");
    }
}
