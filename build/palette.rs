//! The colours of each logo's `${c1}`..`${c6}` placeholders.

/// 256-colour palette for `${c1}`..`${c6}` placeholders, per distro.
///
/// Mostly mirrors neofetch's `set_colors` defaults. Pick something readable
/// if the distro isn't listed.
pub fn for_distro(name: &str) -> [u8; 6] {
    // (c1, c2, c3, c4, c5, c6) — 256-colour codes.
    match name {
        // Existing logos in repo:
        "ubuntu" => [208, 15, 7, 7, 7, 7],
        "arch" => [6, 6, 7, 1, 7, 7], // neofetch `set_colors 6 6 7 1`
        "fedora" | "fedora_silverblue" | "fedora-silverblue" => [12, 7, 7, 7, 7, 7],
        "debian" => [1, 7, 3, 7, 7, 7],
        "nixos" => [4, 6, 7, 7, 7, 7],
        "macos" => [2, 3, 1, 1, 5, 4], // neofetch `set_colors 2 3 1 1 5 4`
        "windows" => [1, 2, 4, 3, 7, 7], // neofetch `set_colors 1 2 4 3` (retro flag)
        "linux" => [7, 8, 3, 7, 7, 7],

        // Ported logos:
        "manjaro" => [2, 7, 2, 2, 2, 2],
        "mint" | "linuxmint" => [2, 7, 2, 2, 2, 2],
        "popos" | "pop_os" | "pop-os" => [6, 7, 6, 6, 6, 6],
        "kali" => [4, 8, 4, 4, 4, 4],
        "gentoo" => [5, 7, 5, 5, 5, 5],
        "void" => [2, 0, 2, 2, 2, 2],
        "alpine" => [4, 7, 4, 4, 4, 4],
        "opensuse" | "opensuse_tumbleweed" | "opensuse_leap" => [2, 7, 2, 2, 2, 2],
        "raspbian" => [1, 2, 1, 1, 1, 1],
        "elementary" => [7, 6, 7, 7, 7, 7],
        "rocky" => [2, 7, 2, 2, 2, 2],
        "alma" | "almalinux" => [1, 7, 3, 4, 5, 6],
        "endeavouros" | "endeavour" => [5, 4, 1, 5, 5, 5],
        "garuda" => [3, 7, 3, 3, 3, 3],
        "asahi" => [5, 7, 5, 5, 5, 5],
        "artix" => [6, 7, 6, 6, 6, 6],
        "centos" => [3, 5, 4, 2, 7, 7],
        "deepin" => [6, 7, 6, 6, 6, 6],
        "devuan" => [5, 7, 5, 5, 5, 5],
        "freebsd" => [1, 7, 3, 7, 7, 7],
        "openbsd" => [3, 7, 6, 1, 8, 7], // neofetch `set_colors 3 7 6 1 8`
        "netbsd" => [5, 7, 7, 7, 7, 7],
        "kde_neon" | "kde-neon" | "neon" => [6, 7, 6, 6, 6, 6],
        "kubuntu" => [4, 7, 4, 4, 4, 4],
        "lubuntu" => [4, 7, 4, 4, 4, 4],
        "xubuntu" => [4, 7, 4, 4, 4, 4],
        "ubuntu_mate" | "ubuntu-mate" => [2, 7, 2, 2, 2, 2],
        "ubuntu_budgie" | "ubuntu-budgie" => [6, 7, 6, 6, 6, 6],
        "mx" | "mxlinux" => [7, 0, 7, 7, 7, 7],
        "parrot" => [6, 7, 6, 6, 6, 6],
        "peppermint" => [1, 7, 1, 1, 1, 1],
        "qubes" => [4, 7, 4, 4, 4, 4],
        "slackware" => [4, 7, 4, 4, 4, 4],
        "solus" => [4, 7, 4, 4, 4, 4],
        "steamos" => [5, 7, 5, 5, 5, 5],
        "tails" => [5, 7, 5, 5, 5, 5],
        "zorin" => [4, 7, 4, 4, 4, 4],
        "arcolinux" | "arco" => [4, 6, 4, 4, 4, 4],
        "archcraft" => [6, 7, 6, 6, 6, 6],
        "archlabs" => [4, 6, 4, 4, 4, 4],
        "blackarch" => [1, 7, 1, 1, 1, 1],
        "cachyos" => [6, 7, 6, 6, 6, 6],
        "crystal" => [6, 7, 6, 6, 6, 6],
        "guix" => [3, 5, 3, 3, 3, 3],
        "haiku" => [3, 7, 3, 3, 3, 3],
        "lite" | "linuxlite" => [3, 7, 3, 3, 3, 3],
        "mageia" => [4, 7, 4, 4, 4, 4],
        "oracle" => [1, 7, 1, 1, 1, 1],
        "redhat" | "rhel" => [1, 7, 1, 1, 1, 1],
        "ubuntu_studio" | "ubuntu-studio" => [4, 7, 4, 4, 4, 4],
        "vanilla" | "vanillaos" => [3, 7, 3, 3, 3, 3],

        _ => [4, 7, 4, 4, 4, 4], // default blue + white
    }
}

/// Parse a leading `# set_colors N N ...` directive into a 6-slot palette
/// (unspecified slots default to 7, the foreground), or `None` if absent.
pub fn parse_directive(line: &str) -> Option<[u8; 6]> {
    let rest = line.trim().strip_prefix("# set_colors")?;
    let mut palette = [7u8; 6];
    for (i, tok) in rest.split_whitespace().take(6).enumerate() {
        if let Ok(v) = tok.parse() {
            palette[i] = v;
        }
    }
    Some(palette)
}
