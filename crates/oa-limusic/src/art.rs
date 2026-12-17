//! Album art for the dial: fetched once per track, cropped square and handed to OpenDeck as JPEG.

use std::{
	sync::{Arc, LazyLock, Mutex},
	time::Duration,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType};

/// The size it has on the strip.
const SIZE: u32 = 56;
const MAX_DOWNLOAD: usize = 4 * 1024 * 1024;

/// Shown with no track, or while the art is loading or failed.
const PLACEHOLDER: &str = concat!(
	r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">"##,
	r##"<rect width="64" height="64" rx="8" fill="#3a3d44"/></svg>"##
);

#[derive(Default)]
struct Art {
	url: String,
	/// JPEG data URI for `url`, once downloaded.
	image: Option<Arc<str>>,
}

static ART: LazyLock<Mutex<Art>> = LazyLock::new(|| Mutex::new(Art::default()));
static HTTP: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

/// The picture to draw for the track whose art is at `url`.
pub fn image_for(url: Option<&str>) -> Arc<str> {
	let art = ART.lock().unwrap();
	match (&art.image, url) {
		(Some(image), Some(url)) if art.url == url => image.clone(),
		_ => PLACEHOLDER.into(),
	}
}

/// Start downloading the art at `url`, unless it is already the current one.
pub fn want(url: Option<String>) {
	// Only web art; anything else keeps the placeholder.
	let Some(url) = url.filter(|url| url.starts_with("http")) else {
		return;
	};
	{
		let mut art = ART.lock().unwrap();
		if art.url == url {
			return;
		}
		*art = Art {
			url: url.clone(),
			image: None,
		};
	}

	tokio::spawn(async move {
		match download(&url).await {
			Ok(image) => {
				{
					let mut art = ART.lock().unwrap();
					// The track may have changed while this was downloading.
					if art.url != url {
						return;
					}
					art.image = Some(image.into());
				}
				crate::player::redraw();
			}
			Err(error) => log::warn!("album art failed: {error}"),
		}
	});
}

pub(crate) async fn download(url: &str) -> Result<String, String> {
	let response = HTTP
		.get(url)
		.timeout(Duration::from_secs(10))
		.send()
		.await
		.and_then(reqwest::Response::error_for_status)
		.map_err(|e| e.to_string())?;
	let bytes = response.bytes().await.map_err(|e| e.to_string())?;
	if bytes.len() > MAX_DOWNLOAD {
		return Err("thumbnail is too large".to_owned());
	}
	tokio::task::spawn_blocking(move || square_jpeg(&bytes))
		.await
		.map_err(|e| e.to_string())?
}

/// Centre-crop to a square (video thumbnails are 16:9, and OpenDeck would stretch them).
fn square_jpeg(bytes: &[u8]) -> Result<String, String> {
	let picture = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
	let square = picture
		.resize_to_fill(SIZE, SIZE, FilterType::Triangle)
		.to_rgb8();
	let mut jpeg = Vec::new();
	JpegEncoder::new_with_quality(&mut jpeg, 85)
		.encode_image(&square)
		.map_err(|e| e.to_string())?;
	Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg)))
}

#[cfg(test)]
mod tests {
	use std::io::Cursor;

	use image::ImageFormat;

	use super::*;

	#[test]
	fn art_comes_out_square() {
		let wide = image::RgbImage::from_pixel(320, 180, image::Rgb([200, 30, 30]));
		let mut jpeg = Vec::new();
		wide.write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg)
			.unwrap();
		let uri = square_jpeg(&jpeg).unwrap();
		let out = STANDARD.decode(uri.split_once(',').unwrap().1).unwrap();
		let out = image::load_from_memory(&out).unwrap();
		assert_eq!((out.width(), out.height()), (SIZE, SIZE));
	}
}
