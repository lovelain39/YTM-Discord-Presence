use crate::Activity;
use image::{ImageReader, Limits, imageops::FilterType};
use reqwest::{Client, Url, redirect::Policy};
use std::{
    io::Cursor,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tiny_skia::{Pixmap, PremultipliedColorU8};
use tokio::sync::watch;

const MAX_BYTES: usize = 3 * 1024 * 1024;
static CURRENT: Mutex<Option<(String, Arc<Pixmap>)>> = Mutex::new(None);

fn source(track: &Activity) -> Option<&str> {
    track.fields["assets"]["large_image"].as_str()
}

pub fn current(track: &Activity) -> Option<Arc<Pixmap>> {
    let url = source(track)?;
    let cache = CURRENT.lock().ok()?;
    let (key, pixels) = cache.as_ref()?;
    (key == url).then(|| pixels.clone())
}

// Only fetch HTTPS artwork from YouTube's image CDNs, never arbitrary URLs
// supplied to the local HTTP endpoint.
fn allowed(value: &str) -> Option<Url> {
    let url = Url::parse(value).ok()?;
    let host = url.host_str()?;
    let trusted = host.ends_with(".ytimg.com")
        || matches!(host, "yt3.googleusercontent.com" | "yt3.ggpht.com")
        || host
            .strip_suffix(".googleusercontent.com")
            .is_some_and(|name| matches!(name.as_bytes(), [b'l', b'h', b'1'..=b'6']));
    (trusted
        && url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

pub fn thumbnail(page: &str) -> Option<String> {
    let url = Url::parse(page).ok()?;
    if url.host_str() != Some("music.youtube.com") || url.path() != "/watch" {
        return None;
    }
    let (_, id) = url.query_pairs().find(|(k, _)| k == "v")?;
    (id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
    .then(|| format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
}

fn decode(bytes: &[u8]) -> Option<Pixmap> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .ok()?
        .resize_to_fill(144, 144, FilterType::Triangle)
        .into_rgba8();
    let mut pixmap = Pixmap::new(144, 144)?;
    for (dst, src) in pixmap.pixels_mut().iter_mut().zip(image.pixels()) {
        let [r, g, b, a] = src.0;
        let premul = |v: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
        *dst = PremultipliedColorU8::from_rgba(premul(b), premul(g), premul(r), a)?;
    }
    Some(pixmap)
}

async fn download(client: &Client, url: Url) -> Option<Pixmap> {
    let mut response = client.get(url).send().await.ok()?;
    if !response.status().is_success() || response.content_length().unwrap_or(0) > MAX_BYTES as u64
    {
        return None;
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || decode(&bytes))
        .await
        .ok()?
}

pub async fn run(mut tracks: watch::Receiver<Option<Activity>>) {
    let Ok(client) = Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(5))
        .build()
    else {
        return;
    };
    let mut failed: Option<(String, Instant)> = None;
    loop {
        let track = tracks.borrow_and_update().clone();
        if let Some(t) = track.filter(|t| t.fresh() && current(t).is_none())
            && let Some(key) = source(&t)
            && !failed
                .as_ref()
                .is_some_and(|(k, at)| k == key && at.elapsed().as_secs() < 30)
            && let Some(url) = allowed(key)
        {
            if let Some(image) = download(&client, url).await {
                if let Ok(mut cache) = CURRENT.lock() {
                    *cache = Some((key.to_owned(), Arc::new(image)));
                }
                failed = None;
            } else {
                failed = Some((key.to_owned(), Instant::now()));
            }
        }
        if tracks.changed().await.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restricted_sources() {
        assert!(allowed("https://lh3.googleusercontent.com/a=w120-h120").is_some());
        assert!(allowed("https://i.ytimg.com.evil.example/a").is_none());
        assert!(allowed("https://i.ytimg.com@127.0.0.1/test").is_none());
        assert!(allowed("http://i.ytimg.com/a").is_none());
        assert!(allowed("https://i.ytimg.com:1234/a").is_none());
        assert!(thumbnail("https://music.youtube.com/watch?v=../bad").is_none());
        assert_eq!(
            thumbnail("https://music.youtube.com/watch?v=dX3k_QDnzHE&list=1").unwrap(),
            "https://i.ytimg.com/vi/dX3k_QDnzHE/mqdefault.jpg"
        );
    }

    #[test]
    fn cover_decodes_and_crops() {
        let image = decode(include_bytes!("../chrome-extension/icons/icon128.png")).unwrap();
        assert_eq!((image.width(), image.height()), (144, 144));
        assert!(decode(b"not an image").is_none());
    }
}
