//! Options for the now-playing line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the now-playing line (`music_player`, `song_format`, `song_shorthand`).
    SongOptions {
        player: String = "auto".to_string(),
        format: String = "%artist% - %album% - %title%".to_string(),
        shorthand: bool = false,
    }
);
