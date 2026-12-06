# App identity: origins, statement name, Mollie profile

## Effective origins

`App.effective_origins: Option<EffectiveOrigins>` is read-only. `get_app` and `update_allowed_origins`
send it; every other app response (`list_apps`, `create_app`, `update_app`, ...) and a server without
this field gives `None`, so `None` does not mean "no origins". A set missing inside the object reads
as empty. `EffectiveOrigins` is `#[non_exhaustive]` and holds three sorted sets:

- `firewall`: origins the browser firewall lets through. When the app's explicit `allowed_origins` is
  empty the firewall is off and every origin passes, even though this set still lists the admin and
  bound origins. Bearer platform tokens and requests without an `Origin` header skip the check.
- `redirect`: origins a payment `redirect_url` may point to. An empty set refuses every redirect.
- `link_base`: origins an `auth_link_base` may be on.

The server decides what each set allows; the SDK has no `allows()` helper.

## Billing settings

`AppBillingSettings` is the GET answer. It gains `statement_name`, `signup_return_url` and
`mollie_profile_id` (all `Option<String>`).

To change settings, send an `AppBillingSettingsUpdate` to `update_app_billing_settings`: every key
the server's PUT accepts is an `Option`, and an unset field is never sent, so the server keeps its
stored value.

```rust
let body = AppBillingSettingsUpdate {
    statement_name: Some("Shop".into()),
    ..Default::default()
};
let saved = client.update_app_billing_settings(org, app, &body).await?;
```

An `AppBillingSettings` body still works, but it re-sends every older field as read (for example
`trial_plan_slug: None` clears the stored slug, and the stored identity values are validated again).

- An empty or whitespace-only string for `statement_name`, `signup_return_url` or `mollie_profile_id`
  clears that value on the server. There is no explicit-`null` API.
- A server without Mollie profile support drops `mollie_profile_id` silently and still answers 200:
  check the value in the returned settings.

## Error codes

Constants (re-exported at the crate root) and the helpers `CopepodError::app_identity_code()`
(`Some(code)` for any of the six codes at its status) and `is_origin_not_allowed()`:

| Status | Code | Meaning |
|---|---|---|
| 403 | `origin_not_allowed` | the request `Origin` is not allowed for the app |
| 422 | `redirect_url_required` | a payment needs a return page and none was sent or configured |
| 422 | `statement_name_invalid` | `statement_name` refused (billing settings PUT or app settings PATCH) |
| 422 | `signup_return_url_invalid` | `signup_return_url` refused (billing settings PUT or app settings PATCH) |
| 422 | `mollie_profile_invalid` | `mollie_profile_id` unknown or blocked at Mollie |
| 422 | `mollie_profile_needs_org_token` | `mollie_profile_id` needs an organisation access token |
