# Content management

The content routes let an organisation's admin, or a key with `content:*` scopes, define content
types, edit and publish entries and manage media, and let a website read what is published. The
contract is copepod's `docs/api-integration-reference.md`, section "Content".

**Credentials.** Admin calls send the signed-in dashboard session's bearer token if there is one,
otherwise the API key, never both; with neither they fail in the SDK before sending. Delivery calls
do the same and send nothing when the client has neither. An app user's session (`app_login`,
`app_refresh`) is never sent on content calls: app users are visitors to content.

## Methods

`C` is `/api/platform/orgs/{org_id}/apps/{app_id}/content`. The scoped names are on
`client.app(org_id, app_id).content()`. The Dart and TypeScript SDKs use the same names in
lowerCamelCase.

| `CopepodClient` method | Route | Credentials | Scoped |
|---|---|---|---|
| `list_content_types` | `GET C/types` | session or key | `list_types` |
| `get_content_type` | `GET C/types/{type}` | session or key | `get_type` |
| `put_content_type` | `PUT C/types/{type}` (`dry_run`) | session or key | `put_type` |
| `manage_content_type_here` | `POST C/types/{type}/manage-here` | session only | `manage_type_here` |
| `delete_content_type` | `DELETE C/types/{type}` | session or key | `delete_type` |
| `list_content_entries` | `GET C/types/{type}/entries` | session or key | `list_entries` |
| `create_content_entry` | `POST C/types/{type}/entries` | session or key | `create_entry` |
| `get_content_entry` | `GET C/entries/{id}` | session or key | `get_entry` |
| `save_content_draft` | `PUT C/entries/{id}/draft` | session or key | `save_draft` |
| `discard_content_draft` | `DELETE C/entries/{id}/draft?rev=` | session or key | `discard_draft` |
| `publish_content_entry` | `POST C/entries/{id}/publish` | session or key | `publish` |
| `cancel_content_schedule` | `DELETE C/entries/{id}/schedule?rev=` | session or key | `cancel_schedule` |
| `unpublish_content_entry` | `POST C/entries/{id}/unpublish` | session or key | `unpublish` |
| `duplicate_content_entry` | `POST C/entries/{id}/duplicate` | session or key | `duplicate` |
| `delete_content_entry` | `DELETE C/entries/{id}?rev=` | session or key | `delete_entry` |
| `list_content_versions` | `GET C/entries/{id}/versions` | session or key | `list_versions` |
| `get_content_version` | `GET C/entries/{id}/versions/{n}` | session or key | `get_version` |
| `restore_content_version` | `POST C/entries/{id}/versions/{n}/restore` | session or key | `restore_version` |
| `list_content_media` | `GET C/media` | session or key | `list_media` |
| `upload_content_media` | `POST C/media` (multipart) | session or key | `upload_media` |
| `get_content_media` | `GET C/media/{id}` | session or key | `get_media` |
| `update_content_media` | `PATCH C/media/{id}` | session or key | `update_media` |
| `replace_content_media_file` | `PUT C/media/{id}/file` (multipart) | session or key | `replace_media_file` |
| `delete_content_media` | `DELETE C/media/{id}` | session or key | `delete_media` |
| `view_content_media` | `GET C/media/{id}/view` (bytes) | session or key | `view_media` |
| `get_content_settings` | `GET C/settings` | session or key | `settings` |
| `put_content_settings` | `PUT C/settings` | session or key | `put_settings` |
| `test_content_webhook` | `POST C/settings/test-webhook` | session or key | `test_webhook` |
| `create_content_preview_token` | `POST C/preview-tokens` | session or key | `preview_token` |
| `list_delivery_entries` | `GET C/delivery/{type}` | session, key or none | `delivery_list` |
| `get_delivery_entry` | `GET C/delivery/{type}/{slug}` | session, key or none | `delivery_get` |
| `get_delivery_single` | `GET C/delivery/single/{type}` | session, key or none | `delivery_single` |
| `get_delivery_sitemap` | `GET C/delivery/sitemap` | session, key or none | `sitemap` |
| `content_media_url` | (no request) full URL of a delivery media path | none | `media_url` |
| `absolute_content_media` | (no request) every media path in Markdown made absolute | none | `absolute_media` |

## Errors

Each code has a constant and a `CopepodError::is_*` helper. For these codes
`CopepodError::api_details()` is the body's `details` object.

| HTTP | Code | Helper |
|---|---|---|
| 400 | `content_bad_query` | `is_content_bad_query` |
| 400 | `content_bad_type` | `is_content_bad_type` |
| 400 | `content_bad_settings` | `is_content_bad_settings` |
| 401 | `content_preview_invalid` | `is_content_preview_invalid` |
| 404 | `content_not_found` | `is_content_not_found` |
| 404 | `content_type_not_found` | `is_content_type_not_found` |
| 404 | `content_entry_not_found` | `is_content_entry_not_found` |
| 404 | `content_media_not_found` | `is_content_media_not_found` |
| 409 | `content_revision_conflict` | `is_content_revision_conflict` |
| 409 | `content_scheduled` | `is_content_scheduled` |
| 409 | `content_slug_taken` | `is_content_slug_taken` |
| 409 | `content_nothing_to_publish` | `is_content_nothing_to_publish` |
| 409 | `content_never_published` | `is_content_never_published` |
| 409 | `content_entry_live` | `is_content_entry_live` |
| 409 | `content_single_exists` | `is_content_single_exists` |
| 409 | `content_type_in_use` | `is_content_type_in_use` |
| 409 | `content_type_destructive` | `is_content_type_destructive` |
| 409 | `content_type_managed_by_code` | `is_content_type_managed_by_code` |
| 409 | `content_managed` | `is_content_managed` |
| 409 | `content_media_in_use` | `is_content_media_in_use` |
| 409 | `content_no_site_url` | `is_content_no_site_url` |
| 413 | `content_too_large` | `is_content_too_large` |
| 415 | `content_media_type` | `is_content_media_type` |
| 422 | `content_invalid` | `is_content_invalid` |
| 503 | `content_upgrading` | `is_content_upgrading` |

Three readers give the details people need most: `content_problems()` (422 `content_invalid`, 400
`content_bad_type`), `content_revision_conflict_details()` (who saved first) and
`content_type_changes()` (409 `content_type_destructive`).

## Using the admin methods

Three rules people get wrong:

1. **Drafts are saved whole.** `save_content_draft` replaces the draft; it is not a patch. Start
   from `entry.draft` (or `entry.live.data` when there is no draft), change it, send all of it.
2. **Every write after a read sends the `rev` it read.** Save, discard, publish, cancel, take down,
   restore and delete take it. A stale one is 409 `content_revision_conflict`, which means someone
   else changed the entry: show who (`content_revision_conflict_details()`) and read it again. Do
   not fetch a fresh `rev` just to make the write go through; that overwrites their work.
3. **The webhook secret is shown once.** Only the `put_content_settings` call that first creates
   the webhook answers `webhook_secret`. Store it straight away.

`publish_content_entry` and `duplicate_content_entry` are not safe to retry blindly: after a lost
answer, read the entry (or the list) first.

In the examples `content` is `client.app(org_id, app_id).content()`.

### Types

```rust,ignore
let plan = content.put_type("blog", &input, true).await?; // dry run: plan.changes
let saved = content.put_type("blog", &input, false).await?;
```

A destructive change needs `input.allow_destructive = Some(true)`. A type with
`managed_by: "code"` refuses an `admin` write until a signed-in admin calls `manage_type_here`.

### Entries

```rust,ignore
let entry = content.create_entry("blog", &json!({ "title": "Hello" }), Some("import:hello")).await?;
let saved = content.save_draft(&entry.id, entry.rev, &json!({ "title": "Hello", "slug": "hello" })).await?;
let live = content
    .publish(&entry.id, &ContentPublishRequest { rev: saved.rev, note: None, at: None })
    .await?;
```

A time in `at` must be at least one minute ahead; the server also refuses more than 366 days.

### Versions

```rust,ignore
let versions = content.list_versions(&entry.id).await?; // newest first
let restored = content.restore_version(&entry.id, 1, live.rev).await?; // into the draft
```

### Media

```rust,ignore
let media = content
    .upload_media(bytes, "cover.png", "image/png", Some("Three servers"), None)
    .await?;
// In entry data: { "cover": { "id": media.id } }, in Markdown: ![alt](media:<id>)
```

Pictures and PDFs up to 25 MB. SVG is refused.

### Settings

```rust,ignore
let settings = content
    .put_settings(&ContentSettingsUpdate {
        site_url: "https://www.example.com".into(),
        preview_path: "/api/preview".into(),
        webhook_path: "/api/content-changed".into(),
        keep_versions: 50,
    })
    .await?;
if let Some(secret) = &settings.webhook_secret {
    store_secret(secret); // never shown again
}
```
