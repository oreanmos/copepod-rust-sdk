# App identity: origins, statement name, Mollie profile

## Effective origins

`App.effective_origins: Option<EffectiveOrigins>` is read-only. It is `None` when the server omits the
key; a set missing inside the object reads as empty. `EffectiveOrigins` holds three sorted sets:

- `firewall`: origins the browser firewall lets through.
- `redirect`: origins a payment `redirect_url` may point to.
- `link_base`: origins an `auth_link_base` may be on.

## Billing settings

`AppBillingSettings` gains `statement_name`, `signup_return_url` and `mollie_profile_id` (all
`Option<String>`). A field left as `None` is omitted from the PUT body, and the server keeps the stored
value when the key is absent. Clearing a value (an explicit `null`) is not exposed yet.

## Error codes

Constants (re-exported at the crate root) and the helpers `CopepodError::app_identity_code()`
(`Some(code)` for any of the six codes at its status) and `is_origin_not_allowed()`:

| Status | Code | Meaning |
|---|---|---|
| 403 | `origin_not_allowed` | the request `Origin` is not allowed for the app |
| 422 | `redirect_url_required` | a payment needs a return page and none was sent or configured |
| 422 | `statement_name_invalid` | `statement_name` refused |
| 422 | `signup_return_url_invalid` | `signup_return_url` refused |
| 422 | `mollie_profile_invalid` | `mollie_profile_id` unknown or blocked at Mollie |
| 422 | `mollie_profile_needs_org_token` | `mollie_profile_id` needs an organisation access token |
