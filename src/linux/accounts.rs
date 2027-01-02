//! User accounts, through NSS, so LDAP and other directory users count too.

use std::{ffi::CStr, mem::MaybeUninit, sync::Mutex};

use super::traits::ReadoutError;

/// A string field of the effective user's passwd entry, looked up through
/// NSS (`getpwuid_r`), so LDAP and other directory users resolve too.
pub(super) fn passwd_field(
    field: fn(&libc::passwd) -> *const libc::c_char,
) -> Result<String, ReadoutError> {
    // SAFETY: `geteuid` cannot fail and touches no memory.
    let uid = unsafe { libc::geteuid() };
    let mut buf = vec![0 as libc::c_char; 1024];
    loop {
        let mut entry = MaybeUninit::<libc::passwd>::zeroed();
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: `entry`, `buf` (of the length passed), and `result` are
        // valid for writes for the duration of the call.
        let rc = unsafe {
            libc::getpwuid_r(
                uid,
                entry.as_mut_ptr(),
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            )
        };
        if rc == libc::ERANGE && buf.len() < 1 << 20 {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        if rc != 0 || result.is_null() {
            return Err(ReadoutError::Other(
                "Unable to read account information.".to_string(),
            ));
        }
        // SAFETY: on success `entry` is initialised and its string pointers
        // point into `buf`, which outlives this borrow.
        let entry = unsafe { entry.assume_init() };
        let ptr = field(&entry);
        if ptr.is_null() {
            return Err(ReadoutError::MetricNotAvailable);
        }
        // SAFETY: a non-null passwd string is NUL-terminated inside `buf`.
        let value = unsafe { CStr::from_ptr(ptr) };
        return value
            .to_str()
            .map(str::to_string)
            .map_err(|_| ReadoutError::Other("Account information is not UTF-8.".to_string()));
    }
}

/// Names of the accounts NSS enumerates that belong to people: UIDs from 1000
/// to 65534 whose shell isn't a login blocker.
pub fn users() -> Vec<String> {
    // `getpwent` iterates state shared by the whole process.
    static PASSWD: Mutex<()> = Mutex::new(());
    let _guard = PASSWD.lock();

    let mut users = Vec::new();
    // SAFETY: the lock makes this the only user of the enumeration.
    unsafe { libc::setpwent() };
    loop {
        // SAFETY: as above.
        let entry = unsafe { libc::getpwent() };
        if entry.is_null() {
            break;
        }
        // SAFETY: a non-null entry and its strings are valid until the next
        // `getpwent`, and everything kept is copied before then.
        let (uid, name, shell) = unsafe {
            let entry = &*entry;
            let text = |ptr: *const libc::c_char| {
                (!ptr.is_null()).then(|| CStr::from_ptr(ptr).to_string_lossy().into_owned())
            };
            (entry.pw_uid, text(entry.pw_name), text(entry.pw_shell))
        };
        let no_login = shell.is_some_and(|s| s.ends_with("/false") || s.ends_with("/uucico"));
        if let Some(name) = name
            && (1000..65535).contains(&uid)
            && !no_login
            && !users.contains(&name)
        {
            users.push(name);
        }
    }
    // SAFETY: as above.
    unsafe { libc::endpwent() };
    users
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn users_match_sysinfo() {
        let mut expected: Vec<String> = sysinfo::Users::new_with_refreshed_list()
            .iter()
            .filter(|u| (1000..65535).contains(&**u.id()))
            .map(|u| u.name().to_string())
            .collect();
        expected.sort();
        let mut found = users();
        found.sort();
        assert_eq!(found, expected);
    }
}
