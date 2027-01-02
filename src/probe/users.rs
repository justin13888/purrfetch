//! The machine's user accounts.

/// Accounts that belong to people rather than services.
#[cfg(target_os = "linux")]
pub(super) fn login_users() -> Vec<String> {
    crate::linux::users()
}

#[cfg(not(target_os = "linux"))]
pub(super) fn login_users() -> Vec<String> {
    sysinfo::Users::new_with_refreshed_list()
        .iter()
        .filter(|user| {
            // On Unix, regular login users fall in the 1000..65535 UID range.
            // Windows identifies users by SID, which has no such numeric range,
            // so the heuristic doesn't apply there — include everyone.
            #[cfg(unix)]
            {
                (1000..65535).contains(&**user.id())
            }
            #[cfg(not(unix))]
            {
                let _ = user;
                true
            }
        })
        .map(|user| user.name().to_string())
        .collect()
}
