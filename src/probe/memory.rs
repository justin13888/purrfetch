//! Memory in use.

use super::ProbeError;

/// Used and total memory, in KiB.
///
/// used = (wired + active + compressed) pages. neofetch uses the same
/// components but hardcodes a 4 KiB page size, which undercounts ~4x on Apple
/// Silicon (16 KiB pages); purr uses the real page size and reports the
/// correct figure (close to Activity Monitor's "Memory Used").
#[cfg(target_os = "macos")]
pub(super) fn used_and_total() -> Result<(u64, u64), ProbeError> {
    use super::command::{run_command, sysctl};

    let total_kib = sysctl("hw.memsize")?
        .parse::<u64>()
        .map_err(|_| ProbeError::MetricsUnavailable)?
        / 1024;
    let vm = run_command("vm_stat", &[])?;
    let (wired, active, compressed) =
        parse_vm_stat_pages(&vm).ok_or(ProbeError::MetricsUnavailable)?;
    let page_bytes = parse_vm_stat_page_size(&vm)
        .or_else(|| sysctl("hw.pagesize").ok()?.parse::<u64>().ok())
        .unwrap_or(4096);
    let used_kib = (wired + active + compressed) * page_bytes / 1024;
    Ok((used_kib, total_kib))
}

/// Used and total memory, in KiB.
#[cfg(not(target_os = "macos"))]
pub(super) fn used_and_total() -> Result<(u64, u64), ProbeError> {
    use super::memory_readout;
    use crate::readout::traits::MemoryReadout as _;

    Ok((memory_readout().used()?, memory_readout().total()?))
}

/// Parse `(wired, active, compressed)` page counts from `vm_stat` output.
#[cfg(any(target_os = "macos", test))]
fn parse_vm_stat_pages(output: &str) -> Option<(u64, u64, u64)> {
    let get = |needle: &str| -> Option<u64> {
        output.lines().find_map(|line| {
            line.trim().strip_prefix(needle).and_then(|rest| {
                let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
                digits.parse::<u64>().ok()
            })
        })
    };
    Some((
        get("Pages wired down:")?,
        get("Pages active:")?,
        get("Pages occupied by compressor:")?,
    ))
}

/// Parse the page size (bytes) from `vm_stat`'s header line
/// ("...(page size of 16384 bytes)").
#[cfg(any(target_os = "macos", test))]
fn parse_vm_stat_page_size(output: &str) -> Option<u64> {
    let line = output.lines().next()?;
    let rest = &line[line.find("page size of ")? + "page size of ".len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vm_stat_pages_and_size() {
        let vm = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\n\
                  Pages free:                               12345.\n\
                  Pages active:                            658691.\n\
                  Pages wired down:                        203437.\n\
                  Pages occupied by compressor:            762997.\n";
        assert_eq!(parse_vm_stat_pages(vm), Some((203437, 658691, 762997)));
        assert_eq!(parse_vm_stat_page_size(vm), Some(16384));
    }
}
