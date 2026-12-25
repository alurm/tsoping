use std::error::Error;

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use jiff::Timestamp;

use crate::FETCH_TIMEOUT;

pub struct Video {
    pub id: String,
    /// "Channel name: Video title".
    pub title: String,
    /// Unix seconds.
    pub published: i64,
}

impl Video {
    pub fn link(&self) -> String {
        format!("https://youtu.be/{}", self.id)
    }

    /// The same video always gets the same ID, so Telegram ignores repeated sends.
    pub fn random_id(&self) -> Option<i64> {
        let bytes = BASE64_URL_SAFE_NO_PAD.decode(&self.id).ok()?;
        Some(i64::from_be_bytes(bytes.try_into().ok()?))
    }
}

fn get(url: &str) -> Result<String, Box<dyn Error>> {
    Ok(ureq::get(url)
        .config()
        .timeout_global(Some(FETCH_TIMEOUT))
        .build()
        .call()?
        .body_mut()
        .read_to_string()?)
}

/// Fetches any public video, whether or not it's in a feed.
pub fn fetch_video(id: &str) -> Result<Video, Box<dyn Error>> {
    let xml = get(&format!(
        "https://www.youtube.com/oembed?format=xml&url=https://youtu.be/{id}"
    ))?;
    let document = roxmltree::Document::parse(&xml)?;
    let text = |tag| {
        let node = document.descendants().find(|node| node.has_tag_name(tag));
        node.and_then(|node| node.text())
            .ok_or(format!("video has no {tag}"))
    };
    Ok(Video {
        id: id.to_owned(),
        title: format!("{}: {}", text("author_name")?, text("title")?),
        published: 0, // Not given, and not needed to post it.
    })
}

/// Fetches the channel's latest videos, oldest first.
pub fn fetch(channel: &str) -> Result<Vec<Video>, Box<dyn Error>> {
    let xml = get(&format!(
        "https://www.youtube.com/feeds/videos.xml?channel_id={channel}"
    ))?;
    let document = roxmltree::Document::parse(&xml)?;

    let mut videos = Vec::new();
    for entry in document
        .descendants()
        .filter(|node| node.has_tag_name("entry"))
    {
        let text = |path: &[&str]| {
            path.iter()
                .try_fold(entry, |node, tag| {
                    node.children().find(|child| child.has_tag_name(*tag))
                })
                .and_then(|node| node.text())
                .ok_or(format!("feed entry has no {}", path.join(" → ")))
        };
        videos.push(Video {
            id: text(&["videoId"])?.to_owned(),
            title: format!("{}: {}", text(&["author", "name"])?, text(&["title"])?),
            published: text(&["published"])?.parse::<Timestamp>()?.as_second(),
        });
    }
    videos.sort_by_key(|video| video.published);
    Ok(videos)
}
