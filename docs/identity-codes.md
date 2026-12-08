# Identity error codes (auth collections)

An app can have several auth collections. A record id is unique across all of them, so these
answers exist. Each one is recognised by its `code` alone (the status is not checked); the
constants are exported at the crate root.

| Code | Status | Helper | Meaning |
| --- | --- | --- | --- |
| `id_taken` (`ID_TAKEN_CODE`) | 409 | `is_id_taken()` | A records create with a client-chosen `id`, or a SQLite import, into an auth collection used an id that an account of another auth collection already holds. Nothing was written. Not sent by: the generated-id paths (register, billing-intent register, magic-link sign-up), which draw again and then answer 500; the admin app-user create, which ignores a client `id`; a row import, which reports `row N: id_taken` in the `errors` of a successful answer. |
| `identity_conflict` (`IDENTITY_CONFLICT_CODE`) | 403 on sign-in, 409 on delete | `is_identity_conflict()` | The id exists in two auth collections. No token is issued until an administrator resolves it. On a delete the answer carries `rows`. Also the answer to a `keep` that names a collection not holding the id, or the collection being deleted. |
| `collection_name_conflict` (`COLLECTION_NAME_CONFLICT_CODE`) | 409 | `is_collection_name_conflict()` | A collection create or rename used a name that is another collection's table (names differing only in case or punctuation are one table). |
| `invalid_identity_resolution` (`INVALID_IDENTITY_RESOLUTION_CODE`) | 400 | `is_invalid_identity_resolution()` | `resolve_identity_conflict` is malformed (no `keep:` prefix, or characters other than letters, digits and `_`). Only a malformed value. |
| `identity_resolution_stale` (`IDENTITY_RESOLUTION_STALE_CODE`) | 409 | `is_identity_resolution_stale()` | The id no longer collides (resolved already, or changed meanwhile), or the re-check inside the write failed. Nothing was deleted; read the record again. |

## Resolving a conflict

A plain `delete_record` of such an id answers 409 `identity_conflict`. The error carries the
rows that hold the id, readable with `err.api_details()`:

```json
{"rows": [{"collection": "users", "created": "...", "verified": false}, ...]}
```

A platform administrator or an API key then deletes (a user JWT caller gets `identity_conflict` with `rows: []`) one row and names the collection whose account stays:

```rust
client
    .delete_record_resolving_identity_conflict("org", "app", "members", "r1", "users")
    .await?;
```

This sends `DELETE .../records/members/r1?resolve_identity_conflict=keep:users`. The deleted
account's sessions and one-time tokens go; the kept account keeps every id-keyed row, but the
id's refresh families all end, so the kept account signs in again too. A `keep` naming a collection
that does not hold the id (or the one being deleted) is answered 409 `identity_conflict` with `rows`. `org`, `app`,
`collection`, `record_id` and `keep` are checked like every other SDK id: a value that is not one
plain path segment is refused with `CopepodError::InvalidArgument` before any request.

## Refreshing a session

`app_refresh` never clears the SDK's token store on failure. When it fails with
`is_identity_conflict()` (403), treat it like a dead session and sign the user out: the refresh
token cannot recover until an administrator resolves the id.
