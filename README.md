# Tsoping

Tsoping is a tool that posts Telegram messages when a YouTube channel uploads videos.

Its name is a portmanteau of "Tsoding", the nickname of a popular recreational programming streamer, and "ping". This tool was originally made to post on Telegram when Tsoding uploads a video on his channel.

## Building

- Nix: `nix build`
- Rust: `cargo build`

## Configuration

### `keys.json`

This file holds the keys:

```json
{
  "bot": "The key for the bot.",
  "application": {
    "id": "The id for the Telegram application.",
    "key": "The key ('hash') for the Telegram application. Both values can be found at https://my.telegram.org/apps."
  }
}
```

### `configuration.json`

This file holds the rest of the configuration:

```json
{
  "destination": "The ID of the Telegram group.",
  "channels": ["<an id for a channel>"]
}
```

- The bot (re)sets a timestamp for a channel when it sees it (re)added. The bot won't notify the group for videos published before that timestamp.
- Feeds are fetched for each channel at startup and then roughly every 30 minutes.
- If a fetch or a send fails, it is logged and retried on the next check.
- A failing channel fetch doesn't block other channels.

## Usage

Create the files `keys.json` and `configuration.json` in the directory where the bot is run, then run `tsoping`. `db.sqlite` will be created in the current directory of the bot. The database contains secrets.

## Changes in the Rust rewrite

This tool was originally written as a hacky mix of Bash and JQ, as an exercise in using JQ as a general purpose programming language. The old version is available in the `bash` branch. This version uses Rust.

The previous version of this tool used the Telegram bot API. This version instead uses MTProto directly, since that allows us to be robust against failure. A `random_id` is supplied with messages, which prevents a TOCTOU race. Before, multiple notifications could be sent for a single video. Random IDs are derived from YouTube video IDs, which are assumed to fit in eight octets.

The previous version of this tool had a hardcoded channel ID (Tsoding's). This version allows a custom list of channels to be supplied.

## Database schema

- A "timestamps" table holds the timestamp for each added channel.
- A "sent" table holds a list of videos which are known to be sent.
- A "session" table stores the Telegram application session token.

## Assumptions

- A YouTube video ID is base64url-encoded and fits into eight octets.
- YouTube publishes an XML feed for each channel at `www.youtube.com/feeds/videos.xml?channel_id=<id>`. [Example feed].
- The XML format is reasonably sane (old videos don't appear as new, etc.)

[Example feed]: https://www.youtube.com/feeds/videos.xml?channel_id=UCrqM0Ym_NbK1fqeQG2VIohg

## FAQ

### How to get the ID of the group?

You should be able to discover the ID by adding the bot to the group, fetching `https://api.telegram.org/bot<secret>/getUpdates`, and looking at the output.

### How to get the ID of a channel?

Open the channel page → More → Share channel → Copy channel ID.

## License

MIT.
