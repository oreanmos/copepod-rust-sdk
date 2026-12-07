# Ids in request paths are validated client-side

Every caller-supplied value the SDK puts into a URL path is checked or encoded before any request.
A refused value returns `CopepodError::InvalidArgument` and nothing is sent.

## Ids and filenames: one plain segment

`org_id`, `app_id`, `collection`, `record_id`, `space_id`, `user_id`, filenames and every other
resource id must be one path segment: not empty, not `.` or `..`, with no leading or trailing space (the URL
parser trims it, so `.. ` would become `..`), and holding none of `/`, `\`, `?`, `#`, `%` or a
control character. Without the check an id such as `..\..\x` is resolved by the URL
parser outside the intended route (`/apps/{app}`) and reaches another endpoint with the caller's
credentials. UUIDs, slugs and ids with `-`, `_`, `.` or `:` (`my-org`, `my_app.v2`, `org:1`) pass.
Spaces and non-ASCII characters are allowed and reach the server percent-encoded (`my note` is
sent as `my%20note`). Product, credit-pack and storage-pack ids and their auth collection refuse whitespace anywhere (non-ASCII
is fine). Space ids are stricter (ASCII, no whitespace) because they also travel in the
`X-Space-Id` header, and some modules (owner-audience, email) accept only ASCII letters, digits, `-`
and `_`.

## Free-form keys: encoded as one segment

The cache key, the feature key (`delete_feature_definition`, `patch_feature_definition`,
`cancel_subscription_addon`) and the environment-variable key may hold any text on the server. They
are percent-encoded as one segment (everything but `A-Za-z0-9-._~`, so `/` becomes `%2F` and `%`
becomes `%25`); only an empty key, `.` and `..` are refused. The signed-file key of `get_signed_file`
keeps its `/` (`app/posts/rec/photo.jpg`) and each part is validated like an id.

## Query values

Query values (`subject_type`, `subject_id`, `target_plan`, `plan_id`, the OAuth `code` and `state`)
never enter the path: they are form-encoded into the query string, so `&`, `=`, `+` and `/` stay
inside their value. `subject_type` and `subject_id` are also checked like ids.

## Builders and not covered

`records(org, app, collection)` and the scoped clients report the error from the call that sends
(`list`, `get_one`, ...). Not covered yet: `ai_gateway_base_url` returns a bare `String` for an
external client and sends nothing itself, so its ids are not checked.

Inside the crate every path is built with the `route!` macro in `src/api/path.rs`; a test scans
`src/` and fails on any placeholder that is neither checked, encoded nor an approved constant.
