//! The track playing now, looked up over MPRIS (D-Bus) through systemd's `busctl`.

use serde_json::Value;

use super::{ProbeError, ProbeResultFunction, ProbeResultValue, ProbeValue, command::run_command};
use crate::config::SongOptions;

/// Build the now-playing probe. Selects the player and renders the configured
/// `song_format`; `song_shorthand` drops the album.
pub fn song_probe_fn(opts: SongOptions) -> ProbeResultFunction {
    Box::new(move || {
        let info = current(&opts.player).ok_or(ProbeError::MetricsUnavailable)?;
        let fmt = if opts.shorthand {
            "%artist% - %title%"
        } else {
            opts.format.as_str()
        };
        let text = fmt
            .replace("%artist%", &info.artist)
            .replace("%album%", &info.album)
            .replace("%title%", &info.title);
        // Collapse empty " - " segments (e.g. missing album) for the default format.
        let text = text
            .split(" - ")
            .filter(|p| !p.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" - ");
        if text.trim().is_empty() {
            return Err(ProbeError::MetricsUnavailable);
        }
        Ok(ProbeResultValue::Single(ProbeValue::Song(text)))
    })
}

const PREFIX: &str = "org.mpris.MediaPlayer2.";

struct SongInfo {
    artist: String,
    album: String,
    title: String,
}

/// Query MPRIS for the current track. `player` is "auto" (prefer a playing
/// one, else the first with metadata) or a bus-name suffix (e.g. "spotify").
fn current(player: &str) -> Option<SongInfo> {
    if !std::env::var("DBUS_SESSION_BUS_ADDRESS").map_or(true, |a| is_local_bus_address(&a)) {
        return None;
    }
    let names = busctl(&[
        "call",
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "ListNames",
    ])?;

    let mut fallback: Option<SongInfo> = None;
    for name in names[0].as_array()?.iter().filter_map(Value::as_str) {
        let Some(suffix) = name.strip_prefix(PREFIX) else {
            continue;
        };
        if player != "auto" && !suffix.eq_ignore_ascii_case(player) {
            continue;
        }
        let Some(info) = property(name, "Metadata").and_then(|m| extract(&m)) else {
            continue;
        };
        if property(name, "PlaybackStatus").is_some_and(|s| s == "Playing") {
            return Some(info);
        }
        fallback.get_or_insert(info);
    }
    fallback
}

/// A property of the MPRIS player that owns the bus name `player`.
fn property(player: &str, name: &str) -> Option<Value> {
    busctl(&[
        "get-property",
        player,
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
        name,
    ])
}

/// Run `busctl` on the session bus and return the data of its reply.
fn busctl(args: &[&str]) -> Option<Value> {
    let options = ["--user", "--json=short", "--auto-start=no", "--timeout=1"];
    let reply = run_command("busctl", &[&options, args].concat()).ok()?;
    let mut reply: Value = serde_json::from_str(&reply).ok()?;
    Some(reply["data"].take())
}

/// Whether every address in a D-Bus address list is a local Unix socket.
/// busctl would otherwise follow `tcp:`/`nonce-tcp:` (network connections)
/// and `unixexec:` (spawns a process) from the environment; desktop
/// sessions always use `unix:`, so the Song field never needs those.
fn is_local_bus_address(addresses: &str) -> bool {
    let mut parts = addresses.split(';').filter(|a| !a.is_empty()).peekable();
    parts.peek().is_some() && parts.all(|a| a.starts_with("unix:"))
}

/// Read a track from `Metadata`, whose values are `{"type": …, "data": …}`.
fn extract(meta: &Value) -> Option<SongInfo> {
    let string_of = |key: &str| meta[key]["data"].as_str().unwrap_or_default().to_string();
    let artist = meta["xesam:artist"]["data"]
        .as_array()
        .and_then(|names| names.iter().map(Value::as_str).collect::<Option<Vec<_>>>())
        .unwrap_or_default()
        .join(", ");
    let info = SongInfo {
        artist,
        album: string_of("xesam:album"),
        title: string_of("xesam:title"),
    };
    if info.artist.is_empty() && info.album.is_empty() && info.title.is_empty() {
        None
    } else {
        Some(info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn song_only_follows_unix_socket_bus_addresses() {
        assert!(is_local_bus_address("unix:path=/run/user/1000/bus"));
        assert!(is_local_bus_address(
            "unix:abstract=/tmp/dbus-x,guid=1;unix:path=/b"
        ));
        assert!(!is_local_bus_address("tcp:host=example.com,port=1234"));
        assert!(!is_local_bus_address("nonce-tcp:host=localhost,port=1"));
        assert!(!is_local_bus_address("unixexec:path=/bin/sh"));
        assert!(!is_local_bus_address(
            "unix:path=/run/bus;tcp:host=x,port=1"
        ));
        assert!(!is_local_bus_address(""));
    }

    #[test]
    fn song_reads_mpris_metadata() {
        use serde_json::json;

        // The shape `busctl --json=short get-property … Metadata` prints.
        let mut meta = json!({
            "xesam:artist": {"type": "as", "data": ["First", "Second"]},
            "xesam:album": {"type": "s", "data": "Album"},
            "xesam:title": {"type": "s", "data": "Title"},
            "mpris:length": {"type": "x", "data": 1},
        });
        let info = extract(&meta).unwrap();
        assert_eq!(info.artist, "First, Second");
        assert_eq!(info.album, "Album");
        assert_eq!(info.title, "Title");

        // A field of the wrong type reads as empty instead of failing the lookup.
        meta["xesam:artist"] = json!({"type": "u", "data": 7});
        assert_eq!(extract(&meta).unwrap().artist, "");
        meta["xesam:artist"] = json!({"type": "au", "data": [7]});
        assert_eq!(extract(&meta).unwrap().artist, "");

        // Nothing displayable means no song.
        let bare = json!({"mpris:length": {"type": "x", "data": 1}});
        assert!(extract(&bare).is_none());
        assert!(extract(&json!(null)).is_none());
    }
}
