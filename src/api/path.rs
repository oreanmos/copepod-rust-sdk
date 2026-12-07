//! The one way a caller-supplied id enters a request path.
//!
//! Every id the SDK puts into a URL (`org_id`, `app_id`, `collection`, `space_id`, ...) is one
//! plain path segment. An id that is not (`..`, `a/b`, `..\..\x`, `%2e%2e`, `a?b`) is refused
//! with [`CopepodError::InvalidArgument`] before any request is built: left alone, the URL
//! parser resolves such a value outside the intended route (`Url::join` reads `\` as `/` and
//! applies dot segments), so a hostile id could reach another endpoint with the caller's
//! credentials.
//!
//! Build paths with `route!`; it checks each id it interpolates. The
//! per-module validators (`validate_id`, `validate_resource_id`, ...) call
//! [`validate_segment`] too, so there is a single rule. Free-form keys that may hold several
//! segments on purpose (cache key, signed-file key, feature key, env-var key, filename) are
//! not ids and are not routed through here.

use crate::error::{CopepodError, Result};

/// Refuse a value that is not one plain path segment: empty, `.` or `..`, or holding `/`, `\`
/// (the URL parser reads it as `/`), `?`, `#`, `%` (percent-encoded dots and slashes), a
/// non-ASCII character, whitespace or a control character. Letters, digits and `- _ . : ~ @ +`
/// (UUIDs, slugs, `org:1`, `my_app.v2`) pass.
pub(crate) fn validate_segment(name: &str, value: &str) -> Result<()> {
    if value.is_empty()
        || value == "."
        || value == ".."
        || value.chars().any(|c| {
            matches!(c, '/' | '\\' | '?' | '#' | '%')
                || !c.is_ascii()
                || c.is_whitespace()
                || c.is_control()
        })
    {
        return Err(CopepodError::InvalidArgument(format!(
            "{name} must be a non-empty id without slashes or whitespace"
        )));
    }
    Ok(())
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
/// Other inline names in the format string (a query value, a constant) are captured unchecked.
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
