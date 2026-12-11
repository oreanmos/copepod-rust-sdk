# API key rotation, lifecycle fields and forced revoke

Requires a Copepod server with the `api_key_lifecycle` table. On older
servers the new `ApiKey` fields deserialise to `None` / `[]` and the rotate
route answers 404.

## Rotate

`rotate_api_key(org, app, key_id, &RotateApiKeyRequest)` posts
`.../api-keys/{key_id}/rotate` with the platform bearer and answers `201`
`RotateApiKeyResponse`:

- `created` is the usual `ApiKeyCreated`: the NEW key's full secret, shown
  **only once**, plus its `api_key` (whose `rotated_from` is the old key id).
- `old_key_expires_at` is when the OLD key stops authenticating:
  `now + grace_hours`. Both keys work during the grace window.
- `redeployed` lists the deployment IDs that got an env-applying redeploy
  because their env was bound to the old key.

`grace_hours` is 1..=168 (server default 24); the SDK refuses anything outside
the range with `CopepodError::InvalidArgument` before any request. `expires_at`
optionally sets the NEW key's expiry (future, at most 2 years ahead on the
server). Both fields are omitted from the body when `None`. A revoked, expired
or already-rotated key answers `409 key_not_rotatable`.

## Lifecycle fields on the key

`list_api_keys` (and key GETs) return `ApiKey` plus the lifecycle fields:
`expires_at`, `rotated_from` and `bound_deployments` (`ApiKeyBoundDeployment {
deployment_id, slug, env_key }`). `last_used` is approximate: the last use
seen by the Raft leader, at hour precision — do not read it as an exact timestamp.
`ApiKeyCreate.expires_at` sets an expiry at creation time.

## Revoke

`revoke_api_key(org, app, key_id)` deletes the key; a key bound to deployment
env vars is refused with `409 api_key_bound` (the message lists the bindings).
`revoke_api_key_forced` sends `?force=true`: the revoke goes through, the
bindings stay in place but stop authenticating.
