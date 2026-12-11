# Deployment env vars bound to an API key

`set_deployment_env(org, deploy, &EnvVarBulkSet)` accepts vars carrying
`from_api_key` instead of a plain value: the var is bound to that app API key
and receives the key's value at deploy time. On the wire a bound var is exactly
`{"key": ..., "from_api_key": ..., "is_secret": ...}` — no `value` key at all.

Exactly one of `value` / `from_api_key` must be set per var; the SDK refuses a
var with neither (or both) with `CopepodError::InvalidArgument` before any
request, matching the server's rule.

Binding a var to a key that is not bound anywhere yet rotates that key
server-side: the PUT answer's var then carries `rotated: true`.

Read-back (`list_deployment_env`) shows a bound var masked (`value` is
`********` when `is_secret`) with `from_api_key` naming the bound key;
unbound vars carry `from_api_key: None`. `DeploymentEnvVar.rotated` appears on
the PUT answer only.
