//! Options for the resolution line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the resolution line (`refresh_rate`).
    ResolutionOptions {
        refresh_rate: bool = false
    }
);
