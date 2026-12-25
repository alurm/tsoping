use rusqlite::{Connection, OptionalExtension, Result, params};

pub fn open(path: &str) -> Result<Connection> {
    let db = Connection::open(path)?;
    // With the default (FULL), a power cut can undo the last commit.
    db.pragma_update(None, "synchronous", "EXTRA")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS channel_timestamps (channel TEXT PRIMARY KEY, timestamp INTEGER NOT NULL);
         CREATE TABLE IF NOT EXISTS sent (video TEXT PRIMARY KEY);
         CREATE TABLE IF NOT EXISTS session (bot TEXT PRIMARY KEY, datacenter INTEGER NOT NULL, key BLOB NOT NULL);",
    )?;
    Ok(db)
}

/// Adds new channels and forgets removed ones, so that re-adding a channel starts fresh.
pub fn set_channels(db: &mut Connection, channels: &[String], now: i64) -> Result<()> {
    let tx = db.transaction()?;
    let known: Vec<String> = tx
        .prepare("SELECT channel FROM channel_timestamps")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_>>()?;
    for channel in known.iter().filter(|c| !channels.contains(c)) {
        tx.execute(
            "DELETE FROM channel_timestamps WHERE channel = ?",
            [channel],
        )?;
    }
    for channel in channels {
        tx.execute(
            "INSERT OR IGNORE INTO channel_timestamps VALUES (?, ?)",
            params![channel, now],
        )?;
    }
    tx.commit()
}

/// Whether a video was published after its channel was added and isn't sent yet.
pub fn is_pending(db: &Connection, channel: &str, video: &str, published: i64) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS (SELECT 1 FROM channel_timestamps WHERE channel = ? AND timestamp <= ?)
            AND NOT EXISTS (SELECT 1 FROM sent WHERE video = ?)",
        params![channel, published, video],
        |row| row.get(0),
    )
}

/// Call only after Telegram confirms the message.
pub fn mark_sent(db: &Connection, video: &str) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO sent VALUES (?)", [video])?;
    Ok(())
}

/// The Telegram datacenter the bot is logged in to, and the key for it.
pub fn session(db: &Connection, bot: &str) -> Result<Option<(i32, [u8; 256])>> {
    db.query_row(
        "SELECT datacenter, key FROM session WHERE bot = ?",
        [bot],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

pub fn save_session(db: &Connection, bot: &str, datacenter: i32, key: &[u8; 256]) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO session VALUES (?, ?, ?)",
        params![bot, datacenter, key],
    )?;
    Ok(())
}

#[test]
fn pending_videos() {
    let db = &mut open(":memory:").unwrap();
    let a = ["a".to_string()];

    set_channels(db, &a, 100).unwrap();
    set_channels(db, &a, 200).unwrap(); // A restart keeps the timestamp.
    assert!(!is_pending(db, "a", "old", 99).unwrap());
    assert!(is_pending(db, "a", "new", 150).unwrap());
    mark_sent(db, "new").unwrap();
    assert!(!is_pending(db, "a", "new", 150).unwrap());

    set_channels(db, &[], 300).unwrap();
    set_channels(db, &a, 400).unwrap(); // Re-adding resets it.
    assert!(!is_pending(db, "a", "missed", 350).unwrap());
}
