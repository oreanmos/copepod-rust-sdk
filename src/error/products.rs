//! Error codes and helpers of the one-off products routes (multi-app-products).

use super::CopepodError;

/// 409 on a product purchase: the caller already owns the product (a `paid` purchase exists).
pub const ALREADY_OWNED_CODE: &str = "already_owned";
/// 404 on a product catalogue write or a purchase: no such product in the app, or it is not on sale.
pub const PRODUCT_NOT_FOUND_CODE: &str = "product_not_found";
/// 409 on product create or update: another product of the app has the key.
pub const PRODUCT_KEY_TAKEN_CODE: &str = "product_key_taken";
/// 409 on product update of `key`, `currency` or `grants`, or on delete: the product has purchases (deactivate it instead).
pub const PRODUCT_HAS_PURCHASES_CODE: &str = "product_has_purchases";
/// 409 on a product refund: no money is held for the purchase (none taken, or already refunded or charged back). After a retried refund it can mean the money has already gone back, possibly by this refund; re-read the purchase.
pub const PURCHASE_NOT_REFUNDABLE_CODE: &str = "purchase_not_refundable";
/// 502 on a product refund: the payment provider refused it; nothing changed.
pub const REFUND_FAILED_CODE: &str = "refund_failed";
/// 409 on a purchase: the `Idempotency-Key` was already used for another product (on a credit pack purchase, for another pack).
pub const IDEMPOTENCY_KEY_REUSED_CODE: &str = "idempotency_key_reused";
/// 409 on deleting a feature definition that a product grants.
pub const FEATURE_IN_USE_CODE: &str = "feature_in_use";
/// 409 on deleting a grant that a purchase backs.
pub const GRANT_MANAGED_BY_PURCHASE_CODE: &str = "grant_managed_by_purchase";
/// 422 on a product write: a field is invalid; the body names it in `field` (see [`CopepodError::product_invalid_field`]).
pub const PRODUCT_INVALID_CODE: &str = "product_invalid";
/// 503: a rolling upgrade holds product writes, purchases, refunds and app-user erasure; retry later.
pub const PRODUCTS_UPGRADING_CODE: &str = "products_upgrading";
/// 404 on a product refund: no such purchase in this app.
pub const PURCHASE_NOT_FOUND_CODE: &str = "purchase_not_found";
/// 422 on a purchase: the billing country is missing or not allowed by the app.
pub const BILLING_COUNTRY_NOT_SUPPORTED_CODE: &str = "billing_country_not_supported";
/// 422 on a purchase: a well-formed HTTPS `redirect_url` (or `http` on localhost or
/// `127.0.0.1`) whose origin is not one of the app's redirect origins. A URL that is not
/// absolute HTTPS is a 400 with no code. Payment recovery answers this 422 for both.
pub const REDIRECT_URL_NOT_ALLOWED_CODE: &str = "redirect_url_not_allowed";
/// 400 on the admin purchase list: unknown `status` filter.
pub const INVALID_STATUS_CODE: &str = "invalid_status";
/// 400 on the admin purchase list: malformed `cursor`.
pub const INVALID_CURSOR_CODE: &str = "invalid_cursor";
/// 400 on the admin purchase list: `limit` is not a whole number from 1.
pub const INVALID_LIMIT_CODE: &str = "invalid_limit";

impl CopepodError {
    /// Whether this is the server's 409 `already_owned`.
    pub fn is_already_owned(&self) -> bool {
        self.api_code() == Some(ALREADY_OWNED_CODE)
    }

    /// Whether this is the server's 404 `product_not_found`.
    pub fn is_product_not_found(&self) -> bool {
        self.api_code() == Some(PRODUCT_NOT_FOUND_CODE)
    }

    /// Whether this is the server's 409 `product_key_taken`.
    pub fn is_product_key_taken(&self) -> bool {
        self.api_code() == Some(PRODUCT_KEY_TAKEN_CODE)
    }

    /// Whether this is the server's 409 `product_has_purchases`.
    pub fn is_product_has_purchases(&self) -> bool {
        self.api_code() == Some(PRODUCT_HAS_PURCHASES_CODE)
    }

    /// Whether this is the server's 409 `purchase_not_refundable`.
    pub fn is_purchase_not_refundable(&self) -> bool {
        self.api_code() == Some(PURCHASE_NOT_REFUNDABLE_CODE)
    }

    /// Whether this is the server's 502 `refund_failed`.
    pub fn is_refund_failed(&self) -> bool {
        self.api_code() == Some(REFUND_FAILED_CODE)
    }

    /// Whether this is the server's 409 `idempotency_key_reused`.
    pub fn is_idempotency_key_reused(&self) -> bool {
        self.api_code() == Some(IDEMPOTENCY_KEY_REUSED_CODE)
    }

    /// Whether this is the server's 409 `feature_in_use`.
    pub fn is_feature_in_use(&self) -> bool {
        self.api_code() == Some(FEATURE_IN_USE_CODE)
    }

    /// Whether this is the server's 409 `grant_managed_by_purchase`.
    pub fn is_grant_managed_by_purchase(&self) -> bool {
        self.api_code() == Some(GRANT_MANAGED_BY_PURCHASE_CODE)
    }

    /// Whether this is the server's 503 `products_upgrading`.
    pub fn is_products_upgrading(&self) -> bool {
        self.api_code() == Some(PRODUCTS_UPGRADING_CODE)
    }

    /// Whether this is the server's 404 `purchase_not_found`.
    pub fn is_purchase_not_found(&self) -> bool {
        self.api_code() == Some(PURCHASE_NOT_FOUND_CODE)
    }

    /// Whether this is the server's 422 `billing_country_not_supported`.
    pub fn is_billing_country_not_supported(&self) -> bool {
        self.api_code() == Some(BILLING_COUNTRY_NOT_SUPPORTED_CODE)
    }

    /// Whether this is the server's 422 `redirect_url_not_allowed`: the origin of the
    /// `redirect_url` is not one of the app's redirect origins (payment recovery also uses
    /// it for a URL that is not HTTPS; other routes answer 400 with no code for that).
    pub fn is_redirect_url_not_allowed(&self) -> bool {
        self.api_code() == Some(REDIRECT_URL_NOT_ALLOWED_CODE)
    }

    /// Whether this is the server's 400 `invalid_status`.
    pub fn is_invalid_status(&self) -> bool {
        self.api_code() == Some(INVALID_STATUS_CODE)
    }

    /// Whether this is the server's 400 `invalid_cursor`.
    pub fn is_invalid_cursor(&self) -> bool {
        self.api_code() == Some(INVALID_CURSOR_CODE)
    }

    /// Whether this is the server's 400 `invalid_limit`.
    pub fn is_invalid_limit(&self) -> bool {
        self.api_code() == Some(INVALID_LIMIT_CODE)
    }

    /// The field a 422 `product_invalid` names (the body's `field`: a product field, or `body`
    /// for an unknown field, an empty update or a body that is not an object). `None` for any other error.
    pub fn product_invalid_field(&self) -> Option<&str> {
        if self.api_code() != Some(PRODUCT_INVALID_CODE) {
            return None;
        }
        self.api_details()?.get("field")?.as_str()
    }
}
