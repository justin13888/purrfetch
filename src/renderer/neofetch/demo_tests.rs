//! Whole reports rendered from the demo presets.

use unicode_width::UnicodeWidthChar;

use super::{NeofetchRenderer, clip::ClipWriter};
use crate::{
    config::{NeofetchRendererConfig, ProbeConfig},
    demo,
};

/// Replay renderer output on a terminal without line wrap, asserting no row
/// passes `width`. Covers only the sequences the renderer emits. Each row
/// holds one char per cell: a wide character's second cell is a NUL.
fn screen(output: &[u8], width: usize) -> Vec<String> {
    let mut rows: Vec<Vec<char>> = vec![vec![]];
    let (mut row, mut col, mut saved) = (0usize, 0usize, (0usize, 0usize));
    let mut chars = std::str::from_utf8(output).unwrap().chars();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next().unwrap() {
                '7' => saved = (row, col),
                '8' => (row, col) = saved,
                '[' => {
                    let mut arg = String::new();
                    let end = loop {
                        match chars.next().unwrap() {
                            c @ '\x40'..='\x7e' => break c,
                            c => arg.push(c),
                        }
                    };
                    match end {
                        'A' => row -= arg.parse::<usize>().unwrap(),
                        'G' => col = arg.parse::<usize>().unwrap() - 1,
                        'J' => {
                            rows.truncate(row + 1);
                            rows[row].truncate(col);
                        }
                        'm' => {}
                        other => panic!("unexpected CSI {other}"),
                    }
                }
                other => panic!("unexpected escape {other}"),
            },
            '\n' => (row, col) = (row + 1, 0),
            c => {
                let cells = c.width().unwrap();
                assert!(col + cells <= width, "row {row} passes column {width}");
                if rows[row].len() < col + cells {
                    rows[row].resize(col + cells, ' ');
                }
                rows[row][col..col + cells].fill('\0');
                rows[row][col] = c;
                col += cells;
            }
        }
        if rows.len() <= row {
            rows.resize(row + 1, vec![]);
        }
    }
    rows.iter()
        .map(|r| r.iter().collect::<String>().trim_end().to_string())
        .collect()
}

/// Progressive output at any width shows the same rows as the unclipped
/// sequential output, each cut at the width.
fn assert_narrow_rows_match(r: &NeofetchRenderer) {
    let mut full = Vec::new();
    r.draw_ascii(ClipWriter::new(&mut full, None), false)
        .unwrap();
    let full = screen(&full, usize::MAX);
    for width in [1, 10, 38, 45, 60, 80, 200] {
        let mut out = Vec::new();
        r.draw_ascii(ClipWriter::new(&mut out, Some(width)), true)
            .unwrap();
        let expected: Vec<String> = full
            .iter()
            .map(|l| {
                let mut cut: Vec<char> = l.chars().take(width).collect();
                // A wide character cut in half is dropped whole.
                if l.chars().nth(width) == Some('\0') {
                    cut.pop();
                }
                cut.iter().collect::<String>().trim_end().to_string()
            })
            .collect();
        assert_eq!(screen(&out, width), expected, "width {width}");
    }
}

#[test]
fn narrow_terminal_keeps_values_on_their_rows() {
    use crate::probe::ProbeType;

    // Every probe yields one value: rows are filled in place.
    let mut config = NeofetchRendererConfig::default();
    config
        .probes
        .retain(|p| matches!(p.probe_type(), ProbeType::OS | ProbeType::Kernel));
    assert_eq!(config.probes.len(), 2);
    assert_narrow_rows_match(&NeofetchRenderer::new_demo(config.clone(), &demo::ARCH));

    // Values start after the cells a wide label and separator take up.
    for probe in &mut config.probes {
        match probe {
            ProbeConfig::OS(o) => o.label = "系统".into(),
            ProbeConfig::Kernel(o) => o.label = "内核版本".into(),
            _ => unreachable!(),
        }
    }
    config.separator = "：".into();
    assert_narrow_rows_match(&NeofetchRenderer::new_demo(config, &demo::ARCH));

    // The server preset has missing values, which forces the re-render pass.
    let config = NeofetchRendererConfig::default();
    assert_narrow_rows_match(&NeofetchRenderer::new_demo(config, &demo::DEBIAN_SERVER));
}

#[test]
fn demo_renderer_uses_preset_identity_and_logo() {
    let r = NeofetchRenderer::new_demo(NeofetchRendererConfig::default(), &demo::ARCH);
    assert_eq!(r.logo_distro(), "Arch Linux");
    let (user, host) = r.title_identity().unwrap();
    assert_eq!((user.as_str(), host.as_str()), ("kt", "tokyo"));
}

#[test]
fn ascii_distro_overrides_demo_logo() {
    let mut config = NeofetchRendererConfig::default();
    config.ascii.distro = Some("gentoo".to_string());
    let r = NeofetchRenderer::new_demo(config, &demo::ARCH);
    assert_eq!(r.logo_distro(), "gentoo");
}
