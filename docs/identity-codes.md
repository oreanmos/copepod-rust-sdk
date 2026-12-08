# Identity error codes (auth collections)

An app can have several auth collections. A record id is unique across all of them, so these
answers exist. Each one is recognised by its `code` alone (the status is not checked); the
constants are exported at the crate root.

| Code | Status | Helper | Meaning |
| --- | --- | --- | --- |
| `id_taken` (`ID_TAKEN_CODE`) | 409 | `is_id_taken()` | An insert into an auth collection (register, records create, row import, SQLite import) used an id that an account of another auth collection already holds. Nothing was written. |
| `identity_conflict` (`IDENTITY_CONFLICT_CODE`) | 403 on sign-in, 409 on delete | `is_identity_conflict()` | The id exists in two auth collections. No token is issued until an administrator resolves it. |
| `collection_name_conflict` (`COLLECTION_NAME_CONFLICT_CODE`) | 409 | `is_collection_name_conflict()` | A collection create or rename used a name that is another collection's table (names differing only in case or punctuation are one table). |
| `invalid_identity_resolution` (`INVALID_IDENTITY_RESOLUTION_CODE`) | 400 | `is_invalid_identity_resolution()` | `resolve_identity_conflict` is not `keep:<auth collection>`. |
| `identity_resolution_stale` (`IDENTITY_RESOLUTION_STALE_CODE`) | 409 | `is_identity_resolution_stale()` | The id is not held by both the deleted and the kept collection. Nothing was deleted; read the rows again. |

## Resolving a conflict

A plain `delete_record` of such an id answers 409 `identity_conflict`. The error carries the
rows that hold the id, readable with `err.api_details()`:

```json
{"rows": [{"collection": "users", "created": "...", "verified": false}, ...]}
```

A platform administrator then deletes one row and names the collection whose account stays:

```rust
client
    .delete_record_resolving_identity_conflict("org", "app", "members", "r1", "users")
    .await?;
```

This sends `DELETE .../records/members/r1?resolve_identity_conflict=keep:users`. The deleted
account's sessions and one-time tokens go; the kept account keeps every id-keyed row. `org`, `app`,
`collection`, `record_id` and `keep` are checked like every other SDK id: a value that is not one
plain path segment is refused with `CopepodError::InvalidArgument` before any request.
