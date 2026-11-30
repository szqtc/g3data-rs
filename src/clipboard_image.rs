//! Clipboard images the platform publishes in a format GPUI does not read.
//!
//! GPUI 0.2.2 asks the Windows clipboard for PNG/GIF/JFIF/SVG and `CF_HDROP`
//! only. Windows' own screenshot tool (Win+Shift+S) and most capture utilities
//! publish a packed `CF_DIB` / `CF_DIBV5` bitmap instead, so `Paste Image` used
//! to claim the clipboard held no image even though the screenshot was there.
//!
//! This module fills that gap: it reads the device-independent bitmap and hands
//! back PNG bytes, which is exactly what [`crate::image_doc::from_bytes`]
//! already accepts. macOS and Linux are covered by GPUI itself; there the
//! platform hook is a no-op.

/// An image on the clipboard that GPUI's own reader did not surface.
///
/// `None` means "nothing extra here", not "the clipboard is empty": the caller
/// only reaches this after GPUI's own clipboard entries came up empty.
pub fn platform_image() -> Option<Vec<u8>> {
    #[cfg(target_os = "windows")]
    {
        windows_dib().and_then(|dib| dib_to_png(&dib).ok())
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// The raw packed bitmap, whichever of the three clipboard formats holds it.
#[cfg(target_os = "windows")]
fn windows_dib() -> Option<Vec<u8>> {
    use clipboard_win::{formats, get_clipboard};

    // `CF_DIB` is the canonical packed bitmap and the one Win+Shift+S writes.
    // `CF_BITMAP` is a GDI handle that a few applications publish instead;
    // clipboard-win converts it to the same header+bits layout. `CF_DIBV5` is
    // the same idea with a V5 header, which the BMP decoder below understands.
    let packed = || -> Option<Vec<u8>> {
        for dib in [
            get_clipboard::<Vec<u8>, _>(formats::RawData(formats::CF_DIB)).ok(),
            get_clipboard::<Vec<u8>, _>(formats::Bitmap).ok(),
            get_clipboard::<Vec<u8>, _>(formats::RawData(formats::CF_DIBV5)).ok(),
        ]
        .into_iter()
        .flatten()
        {
            if !dib.is_empty() {
                return Some(dib);
            }
        }
        None
    };
    packed()
}

/// Re-encode a device-independent bitmap (header followed by pixels, no
/// `BITMAPFILEHEADER`) as PNG.
///
/// The decoder handles every DIB header size Windows writes, top-down as well
/// as bottom-up rows, and the palette/bitfield payloads that follow the header.
/// A 32-bit BI_RGB bitmap carries no alpha, so the decoder reports it as opaque
/// rather than transparent; that matters here because the app paints a
/// transparent image white.
// Only the Windows hook calls this in a normal build; the tests below exercise
// it everywhere so the decoding stays covered on macOS and Linux too.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn dib_to_png(dib: &[u8]) -> Result<Vec<u8>, String> {
    use image::codecs::bmp::BmpDecoder;
    use image::{DynamicImage, ImageFormat};

    let decoder = BmpDecoder::new_without_file_header(std::io::Cursor::new(dib))
        .map_err(|error| format!("clipboard bitmap has an unreadable header: {error}"))?;
    let image = DynamicImage::from_decoder(decoder)
        .map_err(|error| format!("clipboard bitmap could not be decoded: {error}"))?;

    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|error| format!("clipboard bitmap could not be re-encoded: {error}"))?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2x2 24-bit BI_RGB bitmap, rows bottom-up and padded to four bytes.
    fn tiny_dib() -> Vec<u8> {
        let mut dib = Vec::new();
        dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
        dib.extend_from_slice(&2i32.to_le_bytes()); // biWidth
        dib.extend_from_slice(&2i32.to_le_bytes()); // biHeight
        dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        dib.extend_from_slice(&24u16.to_le_bytes()); // biBitCount
        dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        dib.extend_from_slice(&0u32.to_le_bytes()); // biSizeImage
        dib.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
        dib.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
        dib.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
        dib.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
        // Bottom row (BGR: blue, green), then top row (BGR: red, white).
        dib.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0]);
        dib.extend_from_slice(&[0, 0, 255, 255, 255, 255, 0, 0]);
        dib
    }

    #[test]
    fn a_packed_bitmap_becomes_png_bytes() {
        let png = dib_to_png(&tiny_dib()).expect("the DIB decodes");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");

        let image = image::load_from_memory(&png).expect("the PNG decodes");
        assert_eq!((image.width(), image.height()), (2, 2));
        // Bottom-up storage must be flipped back: the top-left pixel is red.
        let red = image.to_rgba8().get_pixel(0, 0).0;
        assert_eq!(red, [255, 0, 0, 255]);
    }

    #[test]
    fn a_truncated_bitmap_is_an_error_not_a_panic() {
        let mut dib = tiny_dib();
        dib.truncate(30);
        assert!(dib_to_png(&dib).is_err());
    }
}
