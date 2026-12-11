# Per-language auth mails (locale)

App users can carry a `locale` — the language of their auth mails — and every
mail request can name one language for that mail only.

- `AppRegisterRequest.locale` is stored (normalised) on the user record.
- `request_password_reset_with_locale`, `request_verification_with_locale`,
  `request_email_change_with_locale` and `request_magic_link` send `locale`
  with that one mail request; it is never stored on the user. The plain
  `request_password_reset` / `request_verification` / `request_email_change`
  are the same calls with `locale: None`.
- `update_me(org, app, collection, &UpdateMeRequest { locale })` patches the
  current app user's own record (`PATCH .../auth/{collection}/me`, app-user
  bearer); today `locale` is the only writable field.

## Validation

The SDK validates `locale` client-side, mirroring the server's BCP 47 shape
rule (`normalize_locale`): lower-cased, `_` read as `-`, a 2–3 letter language
subtag plus at most one 2–8 character alphanumeric region subtag, at most 35
characters — so `pt-br`, `de`, `zh-hans` pass while `e`, `not a locale!` and
over-long tags are refused with `CopepodError::InvalidArgument` before any
request. A syntactically fine tag the server still refuses answers
`422 invalid_locale` (read it with `api_status()` / `api_code()`).
