# Ṭsoping

Ṭsoping is a tool that posts Telegram messages when YouTube channels upload videos.

Its name is a portmanteau of "Tsoding", the nickname of a popular recreational programming streamer, and "ping". This tool was originally made to post on Telegram when Tsoding uploads a video on his channel.

## Building

- Nix: `nix build`
- Rust: `cargo build`

## Configuration

### `keys.toml`

This file holds the keys:

```toml
bot = "123456:ABC..."

# Both values can be found at https://my.telegram.org/apps.
[application]
id = 12345 # A number, so no quotes
key = "0123456789abcdef..." # Telegram calls this a "hash".
```

### `configuration.toml`

This file holds the rest of the configuration:

```toml
# The ID of the Telegram chat
chat = -1001234567890 # A number, so no quotes

channels = [
  "UCrqM0Ym_NbK1fqeQG2VIohg", # Tsoding Daily
]
```

#### How to get the ID of the chat?

Add the bot to the chat or start it there, then open `https://api.telegram.org/bot<bot key>/getUpdates` and look for `chat.id`. If not found, send `/start@<bot username>` to the chat and try again.

#### How to get the ID of a YouTube channel?

Open the channel page → More → Share channel → Copy channel ID.

## Usage

### `tsoping`

1. Create the files `keys.toml` and `configuration.toml` in the directory where the bot is run.
2. Run `tsoping`.

`db.sqlite` will be created in the current directory of the bot. Warning: the database contains secrets.

On NixOS, import `nixosModules.default` from the flake and set `services.tsoping.enable = true`. The bot runs in `/var/lib/tsoping`, so put `keys.toml` and `configuration.toml` there.

### `tsoping post`

`tsoping post <video ID>` posts a specified video to the configured chat.

## Behavior

- The bot (re)sets a timestamp for a channel when it sees it (re)added. The bot won't post videos published before that timestamp.
- Feeds are fetched for each channel at startup and then roughly every 30 minutes.
- A post is the video's thumbnail, captioned with `<channel name>: <video title>` as a link. If Telegram can't get the thumbnail, only the caption is posted.
- If a fetch or a send fails, it is logged and retried on the next check.
- If the bot can't log in or can't find the chat, it exits.
- A failing channel fetch doesn't block other channels.

## Changes in the Rust rewrite

This tool was [originally written] as a hacky mix of Bash and jq, as an exercise in using jq as a general purpose programming language. The old version is available in the `bash` branch. This version uses Rust.

The previous version of this tool used the Telegram Bot API. This version instead uses MTProto directly, since that allows us to be robust against failure. A `random_id` is supplied with messages, which prevents a TOCTOU race. Before, multiple notifications could be sent for a single video. Random IDs are derived from YouTube video IDs.

The previous version of this tool had a hardcoded channel ID (Tsoding's). This version allows a custom list of channels to be supplied.

The previous version of this tool posted plain links and relied on Telegram to generate previews for them. This version posts the thumbnails itself, since Telegram's previews of YouTube links are [currently broken] as of December 2026.

[originally written]: ../../tree/bash
[currently broken]: https://bugs.telegram.org/c/66775

## Database schema

- A "channel_timestamps" table holds the time each channel was added.
- A "sent" table holds a list of videos which are known to be sent.
- A "session" table stores the Telegram application session token.

## Assumptions

- A YouTube video ID is base64url-encoded and fits into eight octets.
- YouTube publishes an XML feed for each channel at `www.youtube.com/feeds/videos.xml?channel_id=<id>`. [Example feed].
- The XML format is reasonably sane (old videos don't appear as new, etc.)

[Example feed]: https://www.youtube.com/feeds/videos.xml?channel_id=UCrqM0Ym_NbK1fqeQG2VIohg

## License

MIT.
