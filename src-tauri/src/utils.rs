use base64::{engine::general_purpose, Engine as _};
use screenshots::image::{DynamicImage, GenericImageView, ImageBuffer, ImageFormat, Rgba};
use std::io::Cursor;

/// Converts an image to a data URL with automatic resizing and JPEG compression.
pub fn image_to_url(image: ImageBuffer<Rgba<u8>, Vec<u8>>) -> Result<String, String> {
    const MAX_WIDTH: u32 = 1920;
    const MAX_HEIGHT: u32 = 1080;

    // Convert RgbaImage to DynamicImage
    let mut img = DynamicImage::ImageRgba8(image.clone());

    // Resize the image if it's too large, preserving aspect ratio
    let (width, height) = img.dimensions();
    if width > MAX_WIDTH || height > MAX_HEIGHT {
        img = img.thumbnail(MAX_WIDTH, MAX_HEIGHT);
    }

    // Encode the image as JPEG
    let mut buffer = Vec::new();
    let mut cursor = Cursor::new(&mut buffer);

    img.write_to(&mut cursor, ImageFormat::Jpeg)
        .map_err(|e| format!("Failed to encode JPEG: {}", e))?;

    // Convert to base64 and create data URL
    let base64_image = general_purpose::STANDARD.encode(&buffer);
    let data_url = format!("data:image/jpeg;base64,{}", base64_image);

    Ok(data_url)
}
