//! Options for the shell line.

use serde::{Deserialize, Serialize};

probe_options!(
    /// Options for the shell line (`shell_path`, `shell_version`).
    ShellOptions {
        path: bool = false,
        version: bool = true,
    }
);

impl ShellOptions {
    /// Render the shell `name` (or the `$SHELL` path), optionally with `version`.
    pub fn format(&self, name: &str, version: Option<&str>) -> String {
        let mut s = if self.path {
            std::env::var("SHELL").unwrap_or_else(|_| name.to_string())
        } else {
            name.to_string()
        };
        if self.version
            && let Some(v) = version
        {
            s.push(' ');
            s.push_str(v);
        }
        s
    }
}
