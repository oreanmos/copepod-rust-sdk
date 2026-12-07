# Ids in request paths are validated client-side

Every id the SDK puts into a URL path (`org_id`, `app_id`, `collection`, `space_id`, `user_id`,
`record_id`, ... and the ids of every other resource) must be one plain path segment. A value that
is empty, is `.` or `..`, or holds `/`, `\`, `?`, `#`, `%`, whitespace, a control or a non-ASCII
character is refused with `CopepodError::InvalidArgument` before any request: nothing is sent.

Without the check, an id such as `..\..\x` is resolved by the URL parser outside the intended route
(`/apps/{app}`) and reaches another endpoint with the caller's credentials. UUIDs, slugs and ids
with `-`, `_`, `.` or `:` (`my-org`, `my_app.v2`, `org:1`) pass. Some modules apply a stricter rule on
top (for example the owner-audience and email ids accept only ASCII letters, digits, `-` and `_`).

Builders that defer the request (`records(org, app, collection)` and the scoped clients) report the
error from the call that sends (`list`, `get_one`, ...). Free-form keys that may legitimately hold
several segments (cache key, signed-file key, feature key, environment-variable key, filenames) are
not ids and keep their own handling.

Inside the crate every path is built with the `route!` macro in `src/api/path.rs`, which checks each
id it interpolates with the same rule (`validate_segment`).
