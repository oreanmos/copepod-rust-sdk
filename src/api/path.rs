//! The one way a caller-supplied value enters a request path or query.
//!
//! Every id the SDK puts into a URL path (`org_id`, `app_id`, `collection`, `record_id`,
//! filenames, ...) is one plain path segment. An id that is not (`..`, `a/b`, `..\..\x`,
//! `%2e%2e`, `a?b`) is refused with [`CopepodError::InvalidArgument`] before any request is
//! built: left alone, the URL parser resolves such a value outside the intended route
//! (`Url::join` reads `\` as `/` and applies dot segments), so a hostile value could reach
//! another endpoint with the caller's credentials.
//!
//! Three tools, all used through `route!` (the only way the SDK builds a path):
//!
//! - ids and filenames are listed after the format string and checked with [`validate_segment`].
//!   Spaces, non-ASCII and other harmless characters are allowed and reach the server
//!   percent-encoded by the URL parser; control characters are refused;
//! - free-form single-segment keys (cache key, feature key, env-var key) go in as
//!   `key = encode_segment("key", key)?`: everything but `A-Za-z0-9-._~` is percent-encoded
//!   (`%` and `/` included), so the key stays one segment; empty, `.` and `..` are refused;
//! - the signed-file key keeps its `/`: `key = seg_path("key", key)?` validates each part;
//! - query values never go into a path: [`with_query`] encodes them.
//!
//! Left for later: `ai_gateway_base_url` returns a bare `String` for an external client and sends
//! nothing, so its ids are not checked (a fallible variant can be added without a break).

use crate::error::{CopepodError, Result};

/// Refuse a value that is not one plain path segment: empty, `.` or `..`, or holding `/`, `\`
/// (the URL parser reads it as `/`), `?`, `#`, `%` (percent-encoded dots and slashes) or a control
/// character. Whitespace inside a value and non-ASCII are allowed (the URL parser percent-encodes
/// them); a blank value and leading or trailing whitespace are refused (`Url::join` trims trailing
/// spaces, so `.. ` would become a dot segment).
pub(crate) fn validate_segment(name: &str, value: &str) -> Result<()> {
    if value.trim().is_empty()
        || value != value.trim()
        || value == "."
        || value == ".."
        || value
            .chars()
            .any(|c| matches!(c, '/' | '\\' | '?' | '#' | '%') || c.is_control())
    {
        return Err(CopepodError::InvalidArgument(format!(
            "{name} must be a non-empty single path segment: not `.` or `..`, with no `/`, `\\`, `?`, `#`, `%` or control character"
        )));
    }
    Ok(())
}

/// [`validate_segment`] plus no whitespace anywhere: the rule of the products, credit-pack and
/// storage-pack routes (server-generated ids and the auth collection). Non-ASCII is allowed.
pub(crate) fn validate_segment_no_space(name: &str, value: &str) -> Result<()> {
    validate_segment(name, value)?;
    if value.chars().any(char::is_whitespace) {
        return Err(CopepodError::InvalidArgument(format!(
            "{name} must not contain whitespace"
        )));
    }
    Ok(())
}

/// Percent-encode a free-form key as ONE path segment: every byte but `A-Za-z0-9-._~` becomes
/// `%XX` (so `/`, `\`, `?`, `#` and `%` itself cannot change the route). Empty, `.` and `..`
/// are refused.
pub(crate) fn encode_segment(name: &str, value: &str) -> Result<String> {
    if value.is_empty() || value == "." || value == ".." {
        return Err(CopepodError::InvalidArgument(format!(
            "{name} must not be empty, `.` or `..`"
        )));
    }
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    Ok(out)
}

/// A multi-segment key (`app/posts/rec/file.jpg`): split on `/` and check every part with
/// [`validate_segment`], so no part is empty, `.`, `..` or smuggles another route.
pub(crate) fn seg_path<'a>(name: &str, value: &'a str) -> Result<&'a str> {
    for part in value.split('/') {
        validate_segment(name, part)?;
    }
    Ok(value)
}

/// Append encoded query parameters to a path.
pub(crate) fn with_query(mut path: String, params: &[(&str, &str)]) -> String {
    if params.is_empty() {
        return path;
    }
    let query = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params)
        .finish();
    path.push('?');
    path.push_str(&query);
    path
}

/// [`validate_segment`], handing the value back so it can be interpolated.
pub(crate) fn seg<'a>(name: &str, value: &'a str) -> Result<&'a str> {
    validate_segment(name, value)?;
    Ok(value)
}

/// `format!` for a request path: every listed identifier is checked with [`seg`] (the `?`
/// returns `InvalidArgument` from the calling function) and then interpolated by name.
///
/// ```ignore
/// let path = route!("api/platform/orgs/{org_id}/apps/{app_id}/roles", org_id, app_id);
/// ```
///
/// Pieces that are already trusted (a base path built by a helper that used this macro) go after
/// a `;` as `name = expr` and are not checked again:
/// `route!("{base}/spaces/{space_id}", space_id; base = base(org_id, app_id)?)`.
/// Other inline names in the format string may only be constants or numbers (`tail`, `verb`);
/// a test scans `src/` and fails on any other unchecked placeholder.
///
/// Use it inside a function returning `Result`.
macro_rules! route {
    ($fmt:literal $(, $id:ident)* $(; $($extra:ident = $value:expr),+)? $(,)?) => {
        format!(
            $fmt
            $(, $id = $crate::api::path::seg(stringify!($id), $id)?)*
            $(, $($extra = $value),+)?
        )
    };
}

pub(crate) use route;
