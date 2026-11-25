# Media uploads and storage usage

## Uploading

`upload_file` returns the raw JSON. `upload_file_with_options` sends the same request and
returns a typed `UploadedFile`:

```rust
let f = client
    .upload_file_with_options(org, app, "users", record, bytes, "a.jpg", "image/jpeg",
        &UploadOptions { transient: true })
    .await?;
```

- `transient: true` adds `?retention=transient`; the server deletes the file after its TTL and
  returns `expires_at`, with or without a media policy. Older servers ignore `retention`: the file is kept and `expires_at` is `None`.
- `size_bytes` is the **stored** size. When the server optimised an image, `original_bytes` holds
  the uploaded size and `optimised` is `Some(true)`.
- `content_type`, `media_kind`, `original_bytes`, `optimised`, `width`, `height` and
  `expires_at` are `Option`s: older servers and apps without a media policy omit them.

## Media codes

Constants (re-exported at the crate root) and the helpers `CopepodError::media_rejection_code()`
(`Some(code)` for any of the four codes on 415, 422 or 503) and `is_media_busy()`:

| Status | Code | Meaning | Retry |
|---|---|---|---|
| 415 | `unsupported_media_type` | the app's media policy refuses the type | no |
| 422 | `media_too_large` | size, pixel or frame limit exceeded | no |
| 422 | `media_processing_failed` | the image could not be decoded or re-encoded | no |
| 503 | `media_busy` | image processing is saturated | **yes**, later |

Only `media_busy` is worth retrying; the server's `retry_after_secs` is not exposed.

## Storage usage

`me_storage_usage(org, app, collection)` reads `GET …/auth/{collection}/me/storage` with the
user's bearer and returns `MeStorageUsage`:

- `used_bytes` includes kept originals; `file_count` and `optimised_saved_bytes` exclude files whose original is kept.
- Older servers answer 404; check `is_route_missing()`.
- `limit_bytes` is `None` when storage is unlimited.
- `by_kind` splits bytes into `image`, `audio` and `other`.

## Path safety

Upload ids are validated (`InvalidArgument` on empty, `.`/`..` or separator characters) and the filename is sent as one percent-encoded path segment; empty, `.` and `..` filenames are refused.
