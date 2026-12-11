# App error reports

`report_errors(org, app, &ErrorReportBatch)` posts
`.../apps/{app_id}/errors/reports` and is **API-key-only**: the configured app
API key goes in `X-API-Key` and no Bearer token is sent, even when the client
also holds a platform token. Without a configured API key the call fails with
`CopepodError::Auth` before any request. The key must carry the
`errors:write` scope (`API_KEY_SCOPE_ERRORS_WRITE`), else the server answers
`403`.

A batch carries 1–50 items (`items`); the SDK refuses anything else with
`CopepodError::InvalidArgument` before any request. The server answers `202`
`{"accepted": n, "rejected": [{"index", "code"}]}`: each invalid item is
rejected alone by index while the rest of the batch is stored (a missing
`stack` is one such per-item rejection — send it when you have it). Over 600
accepted reports a minute per app per node the route answers `429 rate_limited`.

Reports group by `fingerprint` (computed server-side from kind + stack frames
when not given), keep the newest 20 samples per group, and alert the owner about
new groups and regressions.
