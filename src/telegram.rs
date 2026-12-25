use std::{error::Error, sync::Arc};

use grammers_client::{Client, InvocationError, SenderPool, tl};
use grammers_session::{Session, SessionData, storages::MemorySession, types::PeerRef};
use rusqlite::Connection;

use crate::{Keys, db, feed::Video};

/// Reuses the session token saved in the database, or logs in and saves a new one.
pub async fn log_in(db: &Connection, keys: &Keys) -> Result<Client, Box<dyn Error>> {
    // The part of the token before the colon is the bot's ID.
    let bot = keys.bot.split(':').next().unwrap_or_default();

    let mut data = SessionData::default();
    if let Some((datacenter, key)) = db::session(db, bot)?
        && let Some(option) = data.dc_options.get_mut(&datacenter)
    {
        option.auth_key = Some(key);
        data.home_dc = datacenter;
    }

    let session = Arc::new(MemorySession::from(data));
    // Incoming updates are dropped, the bot only sends.
    let SenderPool { runner, handle, .. } =
        SenderPool::new(Arc::clone(&session), keys.application.id);
    let client = Client::new(handle);
    tokio::spawn(runner.run());

    if !client.is_authorized().await? {
        println!("no saved session token, logging in");
        client.bot_sign_in(&keys.bot, &keys.application.key).await?;
        let datacenter = session.home_dc_id()?;
        let key = session
            .dc_option(datacenter)?
            .and_then(|option| option.auth_key);
        db::save_session(db, bot, datacenter, &key.ok_or("no key after logging in")?)?;
    }
    Ok(client)
}

/// Gets the chat's access hash. Telegram refuses messages to supergroups and channels without it.
pub async fn find_chat(
    client: &Client,
    chat: PeerRef,
) -> Result<PeerRef, Box<dyn Error + Send + Sync>> {
    let chat = client.resolve_peer(chat).await?;
    Ok(chat.to_ref().await?.ok_or("no access hash")?)
}

/// Sends the video's thumbnail, captioned with its title as a link. If Telegram can't get the
/// thumbnail, sends just the caption, with a large link preview if possible.
pub async fn send(
    client: &Client,
    peer: PeerRef,
    video: &Video,
    random_id: i64,
) -> Result<(), InvocationError> {
    let link = video.link();
    let mut request = tl::functions::messages::SendMedia {
        message: video.title.clone(),
        entities: Some(vec![
            tl::types::MessageEntityTextUrl {
                offset: 0,
                // Telegram counts in UTF-16 units.
                length: video.title.encode_utf16().count() as i32,
                url: link.clone(),
            }
            .into(),
        ]),
        media: tl::types::InputMediaPhotoExternal {
            url: format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", video.id),
            spoiler: false,
            ttl_seconds: None,
        }
        .into(),
        random_id,
        peer: peer.into(),
        silent: true,
        background: false,
        clear_draft: false,
        noforwards: false,
        update_stickersets_order: false,
        invert_media: false,
        allow_paid_floodskip: false,
        reply_to: None,
        reply_markup: None,
        schedule_date: None,
        schedule_repeat_period: None,
        send_as: None,
        quick_reply_shortcut: None,
        effect: None,
        allow_paid_stars: None,
        suggested_post: None,
    };
    match client.invoke(&request).await {
        Err(InvocationError::Rpc(e)) if e.code == 400 => {
            eprintln!("{link}: couldn't send the thumbnail: {e}");
            request.media = tl::types::InputMediaWebPage {
                url: link,
                force_large_media: true,
                force_small_media: false,
                optional: true,
            }
            .into();
            client.invoke(&request).await?;
        }
        result => {
            result?;
        }
    }
    Ok(())
}
