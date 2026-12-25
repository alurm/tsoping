mod db;
mod feed;
mod telegram;

use std::{env, error::Error, fs, path::Path, process::ExitCode, thread, time::Duration};

use grammers_client::InvocationError;
use grammers_session::types::PeerId;
use jiff::Timestamp;
use serde::{Deserialize, de::DeserializeOwned};
use tokio::{sync::mpsc, time::timeout};

const ABOUT: &str =
    "Tsoping is a tool that posts Telegram messages when YouTube channels upload videos.";

const USAGE: &str = "Usage:
  tsoping                  Watch the channels and post new videos
  tsoping post <video ID>  Post a video now, even if already posted";

const FILES: &str = r#"Tsoping expects the following files to exist in the current directory:

keys.toml: |
  bot = "123456:ABC..." # From @BotFather

  # From https://my.telegram.org/apps
  [application]
  id = 12345
  key = "0123456789abcdef..."

configuration.toml: |
  chat = -1001234567890 # Telegram chat ID
  channels = ["UCrqM0Ym_NbK1fqeQG2VIohg"] # YouTube channel IDs

The state, including the Telegram session token, is saved to db.sqlite.

See https://github.com/alurm/tsoping for more information."#;

/// How long to wait between fetches of the same channel's feed.
const CHECK_INTERVAL: Duration = Duration::from_secs(30 * 60);
/// Without it, a stuck fetch would silently stop the checks of its channel.
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
/// Without it, a stuck send would block all the others. Longer than a minute, because
/// grammers may wait that long by itself when Telegram asks to slow down.
const SEND_TIMEOUT: Duration = Duration::from_secs(2 * 60);

#[derive(Deserialize)]
struct Keys {
    bot: String,
    application: Application,
}

#[derive(Deserialize)]
struct Application {
    id: i32,
    key: String,
}

#[derive(Deserialize)]
struct Configuration {
    chat: i64,
    channels: Vec<String>,
}

fn read_toml<T: DeserializeOwned>(path: &str) -> Result<T, Box<dyn Error>> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    // Not the whole error: it quotes the file, which may hold keys.
    Ok(toml::from_str(&text).map_err(|e| format!("{path}: {}", e.message()))?)
}

/// Fetches a channel's feed forever, passing the videos on.
fn watch(channel: String, videos: mpsc::Sender<(String, Vec<feed::Video>)>) {
    loop {
        match feed::fetch(&channel) {
            Ok(fetched) => {
                println!("{channel}: fetched {} videos", fetched.len());
                if videos.blocking_send((channel.clone(), fetched)).is_err() {
                    return;
                }
            }
            Err(e) => eprintln!("{channel}: couldn't read the feed: {e}"),
        }
        thread::sleep(CHECK_INTERVAL);
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let post = match arguments[..] {
        [] => None,
        ["post", id] => Some(id),
        ["-h" | "--help"] => {
            println!("{ABOUT}\n\n{USAGE}\n\n{FILES}");
            return Ok(());
        }
        _ => {
            return Err(format!("unexpected arguments: {}\n\n{USAGE}", arguments.join(" ")).into());
        }
    };

    let mut missing = vec!["keys.toml", "configuration.toml"];
    missing.retain(|path| !Path::new(path).exists());
    if !missing.is_empty() {
        return Err(format!("missing {}\n\n{FILES}", missing.join(", ")).into());
    }

    let keys: Keys = read_toml("keys.toml")?;
    let configuration: Configuration = read_toml("configuration.toml")?;
    let chat = PeerId::from_bot_api_dialog_id(configuration.chat)
        .ok_or("configuration.toml: invalid chat ID")?
        .to_ambient_ref();

    if configuration.channels.is_empty() {
        return Err("configuration.toml: no channels".into());
    }

    let mut db = db::open("db.sqlite")?;
    // Before anything that can fail, so that videos published in the meantime aren't missed.
    db::set_channels(
        &mut db,
        &configuration.channels,
        Timestamp::now().as_second(),
    )?;

    let client = telegram::log_in(&db, &keys).await?;
    let chat = telegram::find_chat(&client, chat)
        .await
        .map_err(|e| format!("couldn't find the chat: {e}"))?;
    if let Some(id) = post {
        let video = feed::fetch_video(id).map_err(|e| format!("couldn't get the video: {e}"))?;
        // Not made from the video ID, or Telegram would ignore a repeated post.
        let random_id = Timestamp::now().as_nanosecond() as i64;
        telegram::send(&client, chat, &video, random_id).await?;
        println!("{}: posted", video.link());
        return Ok(());
    }

    println!(
        "logged in, watching {} channels",
        configuration.channels.len()
    );

    let (sender, mut receiver) = mpsc::channel(1);
    for channel in configuration.channels {
        let sender = sender.clone();
        thread::spawn(move || watch(channel, sender));
    }
    drop(sender);

    while let Some((channel, videos)) = receiver.recv().await {
        for video in videos {
            if !db::is_pending(&db, &channel, &video.id, video.published)? {
                continue;
            }
            let link = video.link();
            let Some(random_id) = video.random_id() else {
                eprintln!("{link}: unexpected video ID format");
                continue;
            };
            println!("{link}: sending");
            // A failed video isn't marked as sent, so the next check retries it.
            match timeout(
                SEND_TIMEOUT,
                telegram::send(&client, chat, &video, random_id),
            )
            .await
            {
                Ok(Ok(())) => {
                    db::mark_sent(&db, &video.id)?;
                    println!("{link}: sent");
                }
                // The login or the connection is gone for good. A restart fixes that.
                Ok(Err(e @ InvocationError::Dropped(_))) => return Err(e.into()),
                Ok(Err(InvocationError::Rpc(e))) if e.code == 401 => return Err(e.into()),
                Ok(Err(e)) => eprintln!("{link}: couldn't send: {e}"),
                Err(_) => eprintln!("{link}: couldn't send: timed out"),
            }
        }
    }
    Err("all channel threads stopped".into())
}
