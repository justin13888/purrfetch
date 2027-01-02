//! Failures reading or writing a config file.

/// An error enum over an I/O failure and one other cause, displayed as
/// `<prefix>: <cause>`.
macro_rules! config_error {
    ($name:ident, $variant:ident($cause:ty), $prefix:literal) => {
        #[derive(Debug)]
        pub enum $name {
            Io(std::io::Error),
            $variant($cause),
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                match self {
                    Self::Io(e) => write!(f, "IO error: {e}"),
                    Self::$variant(e) => write!(f, concat!($prefix, ": {}"), e),
                }
            }
        }

        impl std::error::Error for $name {
            fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
                match self {
                    Self::Io(e) => Some(e),
                    Self::$variant(e) => Some(e),
                }
            }
        }

        impl From<std::io::Error> for $name {
            fn from(err: std::io::Error) -> Self {
                Self::Io(err)
            }
        }

        impl From<$cause> for $name {
            fn from(err: $cause) -> Self {
                Self::$variant(err)
            }
        }
    };
}

config_error!(
    ConfigParseError,
    Deserialization(toml::de::Error),
    "Deserialization error"
);

config_error!(
    ConfigWriteError,
    Serialization(toml::ser::Error),
    "Serialization error"
);
