use crate::readout::traits::ReadoutError;
use std::fmt;
use tracing::info_span;

use crate::probe::{ProbeList, ProbeResultValue};

pub mod image;
pub mod json;
pub mod neofetch;

pub fn execute_probes_streaming<F>(probe_list: &ProbeList, mut on_result: F)
where
    F: FnMut(usize, &str, Option<ProbeResultValue>),
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        for (index, (label, probe_fn)) in probe_list.iter().enumerate() {
            let tx = tx.clone();
            let label = label.clone();
            s.spawn(move || {
                let _span = info_span!("probe", name = %label).entered();
                let result = probe_fn().ok();
                let _ = tx.send((index, label, result));
            });
        }
        drop(tx);
        for (index, label, result) in rx {
            on_result(index, &label, result);
        }
    });
}

#[derive(Debug)]
pub enum RendererError {
    ReadoutError(ReadoutError),
    PrintError(std::io::Error),
}

impl fmt::Display for RendererError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ReadoutError(_) => "Failed to read config",
            Self::PrintError(_) => "Failed to print",
        })
    }
}

impl std::error::Error for RendererError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadoutError(_) => None,
            Self::PrintError(e) => Some(e),
        }
    }
}

impl From<std::io::Error> for RendererError {
    fn from(err: std::io::Error) -> Self {
        RendererError::PrintError(err)
    }
}

impl From<ReadoutError> for RendererError {
    fn from(err: ReadoutError) -> Self {
        RendererError::ReadoutError(err)
    }
}
