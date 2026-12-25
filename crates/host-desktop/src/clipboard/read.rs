use std::path::Path;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};
use vrcx_0_platform::Error;

use super::{image_mime_type, ClipboardImage};

const CLIPBOARD_IMAGE_FILE_NAME: &str = "clipboard.png";
const MAX_CLIPBOARD_IMAGE_FILE_BYTES: u64 = 64 * 1024 * 1024;

pub fn get_clipboard_text() -> Result<String, Error> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| Error::Custom(format!("clipboard: {e}")))?;
    Ok(clipboard.get_text().unwrap_or_default())
}

pub fn read_clipboard_image() -> Result<Option<ClipboardImage>, Error> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| Error::Custom(format!("clipboard: {e}")))?;

    let image_path = clipboard
        .get()
        .file_list()
        .unwrap_or_default()
        .into_iter()
        .find(|path| path.is_file() && image_mime_type(path).is_some());
    if let Some(path) = image_path {
        return read_clipboard_image_file(&path).map(Some);
    }

    let image = match clipboard.get().image() {
        Ok(image) => image,
        Err(arboard::Error::ContentNotAvailable) => return Ok(None),
        Err(e) => return Err(Error::Custom(format!("clipboard image: {e}"))),
    };
    let png = encode_rgba_png(image.width, image.height, &image.bytes)?;
    Ok(Some(ClipboardImage {
        file_name: CLIPBOARD_IMAGE_FILE_NAME.into(),
        mime_type: "image/png".into(),
        data_base64: B64.encode(png),
    }))
}

fn read_clipboard_image_file(path: &Path) -> Result<ClipboardImage, Error> {
    let size = std::fs::metadata(path)
        .map_err(|e| Error::Custom(format!("read clipboard image {}: {e}", path.display())))?
        .len();
    if size > MAX_CLIPBOARD_IMAGE_FILE_BYTES {
        return Err(Error::Custom(format!(
            "clipboard image is larger than {} MB: {}",
            MAX_CLIPBOARD_IMAGE_FILE_BYTES / (1024 * 1024),
            path.display()
        )));
    }
    let bytes = std::fs::read(path)
        .map_err(|e| Error::Custom(format!("read clipboard image {}: {e}", path.display())))?;
    let mime_type = vrcx_0_core::image_sniff::sniff_image_mime(&bytes)
        .filter(|mime| *mime != "image/tiff")
        .ok_or_else(|| Error::Custom(format!("unsupported image format: {}", path.display())))?;
    Ok(ClipboardImage {
        file_name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| CLIPBOARD_IMAGE_FILE_NAME.into()),
        mime_type: mime_type.into(),
        data_base64: B64.encode(bytes),
    })
}

fn encode_rgba_png(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>, Error> {
    let width =
        u32::try_from(width).map_err(|_| Error::Custom("clipboard image too wide".into()))?;
    let height =
        u32::try_from(height).map_err(|_| Error::Custom("clipboard image too tall".into()))?;
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(rgba, width, height, ExtendedColorType::Rgba8)
        .map_err(|e| Error::Custom(format!("encode clipboard image: {e}")))?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_bitmap_is_encoded_as_png_with_original_size() -> Result<(), Error> {
        let rgba = [255u8, 0, 0, 255].repeat(6);
        let png = encode_rgba_png(3, 2, &rgba)?;
        let decoded = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .map_err(|e| Error::Custom(format!("decode png: {e}")))?;

        assert_eq!((decoded.width(), decoded.height()), (3, 2));
        assert_eq!(decoded.to_rgba8().into_raw(), rgba);
        Ok(())
    }

    const JPEG_BYTES: &[u8] = b"\xFF\xD8\xFF\xE0jpeg-bytes";

    fn clipboard_test_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vrcx-0-clipboard-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copied_image_file_keeps_its_name_and_type() -> Result<(), Error> {
        let dir = clipboard_test_dir("name");
        let path = dir.join("sea.JPG");
        std::fs::write(&path, JPEG_BYTES).map_err(|e| Error::Custom(e.to_string()))?;

        let image = read_clipboard_image_file(&path)?;
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(image.file_name, "sea.JPG");
        assert_eq!(image.mime_type, "image/jpeg");
        assert_eq!(image.data_base64, B64.encode(JPEG_BYTES));
        Ok(())
    }

    #[test]
    fn a_copied_file_reports_the_type_of_its_content() -> Result<(), Error> {
        let dir = clipboard_test_dir("content-type");
        let path = dir.join("renamed.png");
        std::fs::write(&path, JPEG_BYTES).map_err(|e| Error::Custom(e.to_string()))?;

        let image = read_clipboard_image_file(&path)?;
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(image.mime_type, "image/jpeg");
        Ok(())
    }

    #[test]
    fn a_copied_file_that_is_not_an_image_is_rejected() {
        let dir = clipboard_test_dir("not-image");
        let path = dir.join("clip.png");
        std::fs::write(&path, b"not an image").unwrap();

        let result = read_clipboard_image_file(&path);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(result.is_err());
    }

    #[test]
    fn an_oversized_copied_file_is_rejected_without_reading_it() {
        let dir = clipboard_test_dir("oversized");
        let path = dir.join("huge.png");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MAX_CLIPBOARD_IMAGE_FILE_BYTES + 1).unwrap();
        drop(file);

        let result = read_clipboard_image_file(&path);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(result.is_err());
    }
}
