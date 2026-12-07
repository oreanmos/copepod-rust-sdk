# One-off products

A product is something an app sells once and the buyer keeps (a lifetime unlock, an add-on,
a cosmetic): a key, a name, a price and the user features it grants. Money is integer minor
units; `currency` is `GBP` or `EUR`. Name and description are plain text: render them as
text, never as HTML or markdown. None of these routes sends an `X-API-Key`.

## Which client

| Caller | Token | Methods |
|---|---|---|
| Org admin | platform bearer (an API key or an app-user token is refused) | `list_products`, `create_product`, `update_product`, `delete_product`, `list_product_purchases`, `refund_product_purchase` |
| App user | that user's own app-user token, under the auth `collection` that holds them | `list_my_products`, `purchase_product`, `my_product_purchases`, `my_product_purchase` |

## Catalogue (org admin)

| Method | Call |
|---|---|
| `list_products(org_id, app_id)` | `GET products` -> `Vec<Product>`, active and inactive, oldest first |
| `create_product(org_id, app_id, &ProductCreate)` | `POST products` -> `Product` (201) |
| `update_product(org_id, app_id, product_id, &ProductUpdate)` | `PATCH products/{id}` -> `Product`; only the `Some` fields are sent |
| `delete_product(org_id, app_id, product_id)` | `DELETE products/{id}` (204) |

`ProductCreate.description` and `.active` are omitted when `None` (the server stores `""` and
`true`). Once anyone has started a purchase of a product, in any status, its `key`,
`currency` and `grants` are locked: a `ProductUpdate` carrying any of them is 409
`product_has_purchases` and changes nothing, and so is `delete_product`. To stop selling a
product people own, update it with `active: Some(false)`: owners keep it. A validation
failure is 422 `product_invalid`; `err.product_invalid_field()` names the field (`body` for an
unknown field). An update that sets no field is sent as `{}` and the server answers 422
`product_invalid` with field `body`.

## Buying (app user)

| Method | Call |
|---|---|
| `list_my_products(org_id, app_id, collection)` | `GET me/products` -> `Vec<MyProduct>`: the active products plus the inactive ones the caller owns, each with `owned` |
| `purchase_product(org_id, app_id, collection, product_key, idempotency_key, &ProductPurchaseRequest)` | `POST me/products/{key}/purchase` -> `ProductPurchase` |
| `my_product_purchases(org_id, app_id, collection, limit, offset)` | `GET me/product-purchases` -> `ProductPurchaseList`, newest first |
| `my_product_purchase(org_id, app_id, collection, purchase_id)` | `GET me/product-purchases/{id}` -> `ProductPurchase` (404 for another user's, with no error code: check `api_status() == Some(404)`) |

`purchase_product` answers a `pending` purchase whose `checkout_url` is where to send the
buyer. Nothing is owned until the payment provider's webhook marks it `paid`, so poll
`my_product_purchase` until the status is no longer `pending` (`paid`, `failed`, `expired` or
`cancelled`), or re-read `list_my_products` for `owned`. The key is 1-160 ASCII
letters, digits, `.:_-`; a retry with the same key returns the same purchase and link. The
price is always the catalogue's. `product_key` must match the server's key rule
(1-48 lowercase letters, digits or `-`, not starting with `-`), and every id and `collection`
must be a single path segment: a value with `/ ? # \ %`, whitespace or control characters,
or `.` or `..`, is refused before any request. `redirect_url` is trimmed and must be HTTPS (`http` only for localhost and 127.0.0.1) in the
app's redirect origins; a URL that is not HTTPS is a 400 with no code; a blank `billing_country` is not sent. Arguments are checked before any
request. `status` is a string (`pending`, `paid`, `failed`, `expired`, `cancelled`,
`refunded`, `charged_back`); only `paid` is owned.

`my_product_purchases` pages by `limit` (default 50, at most 100) and `offset`.

## Purchases and refunds (org admin)

| Method | Call |
|---|---|
| `list_product_purchases(org_id, app_id, &ProductPurchaseFilter)` | `GET product-purchases?user_id&product_id&status&limit&cursor` -> `AdminProductPurchaseList` |
| `refund_product_purchase(org_id, app_id, purchase_id)` | `POST product-purchases/{id}/refund` -> `AdminProductPurchase` |

The admin list pages by cursor: while `next_cursor` is `Some`, call again with the same
filter and `filter.cursor` set to it; `None` is the last page. `limit` defaults to 50 and is
capped at 100. Each item is the purchase plus `user_id`, `user_erased` (the purchase stays as
a billing record) and `refundable`.

A refund sends no body and is always the full price: there are no partial refunds.

- `Ok`: the refund is recorded, also when the payment provider had already returned the money.
- 502 `refund_failed`: the provider refused; nothing changed.
- 409 `purchase_not_refundable`: the purchase is not refundable (already refunded, charged
  back, or never paid). Re-read it with `list_product_purchases` before telling anyone the
  refund did not happen.
- 404 `purchase_not_found`; 503 `products_upgrading`: nothing was done, retry later.
- 503 `billing_reconciliation_required` (`is_billing_reconciliation_required()`; older servers
  send the same 503 without a code), a 500, or a transport error after the request was sent: the
  refund may exist at the provider. Send the same request once more and read the outcome as above.
  Never retry in a loop.

## Error codes

Read with `err.api_code()` or the `err.is_*()` helper; constants are exported at the crate
root.

| Code | Status | Constant | Meaning |
|---|---|---|---|
| `product_invalid` | 422 | `PRODUCT_INVALID_CODE` | a product field is invalid; `product_invalid_field()` |
| `product_not_found` | 404 | `PRODUCT_NOT_FOUND_CODE` | unknown product id, or unknown or inactive key on purchase |
| `product_key_taken` | 409 | `PRODUCT_KEY_TAKEN_CODE` | another product of the app has the key |
| `product_has_purchases` | 409 | `PRODUCT_HAS_PURCHASES_CODE` | key, currency, grants or delete on a product with purchases |
| `already_owned` | 409 | `ALREADY_OWNED_CODE` | the caller has a `paid` purchase of it |
| `idempotency_key_reused` | 409 | `IDEMPOTENCY_KEY_REUSED_CODE` | on a purchase, the key was used for another product (on a pack purchase, another pack) |
| `redirect_url_not_allowed` | 422 | `REDIRECT_URL_NOT_ALLOWED_CODE` | HTTPS (or localhost `http`) but its origin is not one of the app's redirect origins; not-HTTPS is a 400 with no code (payment recovery answers this 422 for both) |
| `billing_country_not_supported` | 422 | `BILLING_COUNTRY_NOT_SUPPORTED_CODE` | the app does not allow the country, or none is known |
| `purchase_not_found` | 404 | `PURCHASE_NOT_FOUND_CODE` | refund of an id that is not a purchase of the app |
| `purchase_not_refundable` | 409 | `PURCHASE_NOT_REFUNDABLE_CODE` | no money held (none taken, already refunded or charged back) |
| `refund_failed` | 502 | `REFUND_FAILED_CODE` | the provider refused; nothing changed |
| `invalid_status` / `invalid_cursor` / `invalid_limit` | 400 | `INVALID_STATUS_CODE` / `INVALID_CURSOR_CODE` / `INVALID_LIMIT_CODE` | bad admin list query |
| `products_upgrading` | 503 | `PRODUCTS_UPGRADING_CODE` | rolling upgrade holds product writes, purchases, refunds and app-user erasure; retry |
| `feature_in_use` | 409 | `FEATURE_IN_USE_CODE` | `delete_feature_definition` of a feature a product grants |
| `grant_managed_by_purchase` | 409 | `GRANT_MANAGED_BY_PURCHASE_CODE` | `delete_feature_grant` of a grant a purchase backs |
