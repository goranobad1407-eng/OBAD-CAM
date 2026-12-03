//! Write the OBAD-CAM application icon as a Windows `.ico` from the code-drawn mark, so the
//! committed packaging icon and the running window use one source of truth.
//!
//! `cargo run -p solidcraft-viewport --example export_icon -- assets/branding/obad-cam/obad-cam.ico`

fn main() -> Result<(), String> {
    let out = std::env::args().nth(1).ok_or_else(|| "usage: export_icon <out.ico|out.png>".to_string())?;
    if out.to_ascii_lowercase().ends_with(".png") {
        let rgba = solidcraft_viewport::app_icon::rgba(256)?;
        let png = solidcraft_viewport::png(256, 256, rgba).ok_or_else(|| "PNG encoding failed".to_string())?;
        std::fs::write(&out, png).map_err(|e| format!("{out}: {e}"))?;
        println!("{out}: {} bytes", std::fs::metadata(&out).map_err(|e| e.to_string())?.len());
        return Ok(());
    }
    let sizes = [16usize, 20, 24, 32, 40, 48, 64, 128, 256];
    let images = sizes
        .into_iter()
        .map(|size| {
            let rgba = solidcraft_viewport::app_icon::rgba(size)?;
            let png = solidcraft_viewport::png(size, size, rgba).ok_or_else(|| format!("{size}px: PNG encoding failed"))?;
            Ok((size, png))
        })
        .collect::<Result<Vec<_>, String>>()?;
    std::fs::write(&out, ico(&images)).map_err(|e| format!("{out}: {e}"))?;
    println!("{out}: {} bytes", std::fs::metadata(&out).map_err(|e| e.to_string())?.len());
    Ok(())
}

/// A Windows icon file holding PNG images (Vista and later read these).
fn ico(images: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let count = images.len() as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (size, data) in images {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in images {
        out.extend_from_slice(data);
    }
    out
}
