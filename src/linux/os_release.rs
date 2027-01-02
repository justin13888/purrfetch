//! The distribution's name, from os-release(5) files.

/// `NAME VERSION` from os-release text, else `NAME VERSION_ID`, else `NAME`.
pub(super) fn distribution_from(os_release: &str) -> String {
    let (mut name, mut version, mut version_id) = ("", "", "");
    for line in os_release.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = unquote(value.trim());
        match key {
            "NAME" => name = value,
            "VERSION" => version = value,
            "VERSION_ID" => version_id = value,
            _ => {}
        }
    }
    match (version, version_id) {
        ("", "") => name.to_string(),
        ("", id) => format!("{name} {id}"),
        (v, _) => format!("{name} {v}"),
    }
}

fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote) {
            return &value[1..value.len() - 1];
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distribution_prefers_version_then_version_id() {
        assert_eq!(
            distribution_from(
                "NAME=\"Fedora Linux\"\nVERSION=\"44 (Workstation Edition)\"\nVERSION_ID=44\n"
            ),
            "Fedora Linux 44 (Workstation Edition)"
        );
        assert_eq!(
            distribution_from("PRETTY_NAME='Arch Linux'\nNAME='Arch Linux'\nVERSION_ID=rolling\n"),
            "Arch Linux rolling"
        );
        assert_eq!(distribution_from("NAME=Gentoo\n# VERSION=x\n"), "Gentoo");
    }
}
