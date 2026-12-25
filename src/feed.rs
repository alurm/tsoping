use std::error::Error;

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use jiff::Timestamp;

use crate::FETCH_TIMEOUT;

pub struct Video {
    pub id: String,
    /// Unix seconds.
    pub published: i64,
}

impl Video {
    /// The same video always gets the same ID, so Telegram ignores repeated sends.
    pub fn random_id(&self) -> Option<i64> {
        let bytes = BASE64_URL_SAFE_NO_PAD.decode(&self.id).ok()?;
        Some(i64::from_be_bytes(bytes.try_into().ok()?))
    }
}

/// Fetches the channel's latest videos, oldest first.
pub fn fetch(channel: &str) -> Result<Vec<Video>, Box<dyn Error>> {
    let url = format!("https://www.youtube.com/feeds/videos.xml?channel_id={channel}");
    let xml = ureq::get(url)
        .config()
        .timeout_global(Some(FETCH_TIMEOUT))
        .build()
        .call()?
        .body_mut()
        .read_to_string()?;
    let document = roxmltree::Document::parse(&xml)?;

    let mut videos = Vec::new();
    for entry in document
        .descendants()
        .filter(|node| node.has_tag_name("entry"))
    {
        let text = |tag| {
            let node = entry.children().find(|node| node.has_tag_name(tag));
            node.and_then(|node| node.text())
                .ok_or(format!("feed entry has no {tag}"))
        };
        videos.push(Video {
            id: text("videoId")?.to_owned(),
            published: text("published")?.parse::<Timestamp>()?.as_second(),
        });
    }
    videos.sort_by_key(|video| video.published);
    Ok(videos)
}
