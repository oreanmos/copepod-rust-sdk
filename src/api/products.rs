//! One-off products (multi-app-products): something an app sells once and the buyer keeps.
//!
//! Two kinds of caller use two kinds of client:
//!
//! - **Org admin** (a client holding the admin's platform bearer; an API key or an app-user
//!   token is refused): the catalogue ([`list_products`](CopepodClient::list_products),
//!   [`create_product`](CopepodClient::create_product),
//!   [`update_product`](CopepodClient::update_product),
//!   [`delete_product`](CopepodClient::delete_product)) and the purchases
//!   ([`list_product_purchases`](CopepodClient::list_product_purchases),
//!   [`refund_product_purchase`](CopepodClient::refund_product_purchase)).
//! - **App user** (a client holding that user's own app-user token): the `me/*` routes
//!   ([`list_my_products`](CopepodClient::list_my_products),
//!   [`purchase_product`](CopepodClient::purchase_product),
//!   [`my_product_purchases`](CopepodClient::my_product_purchases),
//!   [`my_product_purchase`](CopepodClient::my_product_purchase)).
//!
//! Arguments are validated before any request, and no `X-API-Key` is sent on these routes.
//! Errors keep the server's status and code; see the `*_CODE` constants and the
//! `CopepodError::is_*` helpers.

use reqwest::Method;

use super::credit_packs::{validate_idempotency_key, validate_segment};
use crate::client::CopepodClient;
use crate::error::{CopepodError, Result};
use crate::models::{
    AdminProductPurchase, AdminProductPurchaseList, MyProduct, Product, ProductCreate,
    ProductPurchase, ProductPurchaseFilter, ProductPurchaseList, ProductPurchaseRequest,
    ProductUpdate,
};

fn app_base(org_id: &str, app_id: &str) -> String {
    format!("api/platform/orgs/{org_id}/apps/{app_id}")
}

fn me_base(org_id: &str, app_id: &str, collection: &str) -> String {
    format!("{}/auth/{collection}/me", app_base(org_id, app_id))
}

impl CopepodClient {
    /// The app's whole catalogue, active and inactive, oldest first.
    ///
    /// `GET .../apps/{app_id}/products`. Use a client holding an org admin's platform bearer;
    /// app users read the catalogue through [`list_my_products`](Self::list_my_products).
    pub async fn list_products(&self, org_id: &str, app_id: &str) -> Result<Vec<Product>> {
        self.get(&format!("{}/products", app_base(org_id, app_id)))
            .await
    }

    /// Add a product to the catalogue; returns it (201).
    ///
    /// `POST .../apps/{app_id}/products`. Org admin only. Errors: 422 `product_invalid` (the
    /// field is [`CopepodError::product_invalid_field`]), 409 `product_key_taken`, 503
    /// `products_upgrading`.
    pub async fn create_product(
        &self,
        org_id: &str,
        app_id: &str,
        body: &ProductCreate,
    ) -> Result<Product> {
        self.post(&format!("{}/products", app_base(org_id, app_id)), body)
            .await
    }

    /// Change a product; only the fields set in `body` are sent.
    ///
    /// `PATCH .../apps/{app_id}/products/{product_id}`. Org admin only. Once anyone has started
    /// a purchase of the product, `key`, `currency` and `grants` are locked: a patch carrying
    /// any of them is 409 `product_has_purchases` and changes nothing, even if it also carried
    /// a name or price. To stop selling a bought product, set `active` to `false`. Other
    /// errors: 404 `product_not_found`, 409 `product_key_taken`, 422 `product_invalid`, 503
    /// `products_upgrading`.
    pub async fn update_product(
        &self,
        org_id: &str,
        app_id: &str,
        product_id: &str,
        body: &ProductUpdate,
    ) -> Result<Product> {
        validate_segment("product_id", product_id)?;
        self.patch(
            &format!("{}/products/{product_id}", app_base(org_id, app_id)),
            body,
        )
        .await
    }

    /// Delete a product (204).
    ///
    /// `DELETE .../apps/{app_id}/products/{product_id}`. Org admin only. A product with any
    /// purchase, in any status, cannot be deleted (409 `product_has_purchases`): deactivate it
    /// with [`update_product`](Self::update_product) instead. Other errors: 404
    /// `product_not_found`, 503 `products_upgrading`.
    pub async fn delete_product(&self, org_id: &str, app_id: &str, product_id: &str) -> Result<()> {
        validate_segment("product_id", product_id)?;
        self.delete(&format!(
            "{}/products/{product_id}",
            app_base(org_id, app_id)
        ))
        .await
    }

    /// The products on sale and the inactive ones the caller owns, oldest first, each with
    /// whether the caller owns it.
    ///
    /// `GET .../auth/{collection}/me/products`. Use a client holding the app user's own token.
    pub async fn list_my_products(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
    ) -> Result<Vec<MyProduct>> {
        self.get(&format!("{}/products", me_base(org_id, app_id, collection)))
            .await
    }

    /// Start buying a product; returns a `pending` purchase with the checkout URL to send the
    /// buyer to.
    ///
    /// `POST .../auth/{collection}/me/products/{product_key}/purchase` with an
    /// `Idempotency-Key` (1-160 ASCII letters, digits, `.:_-`): a retry with the same key
    /// returns the same purchase and link. Use a client holding the app user's own token. The
    /// price is the catalogue's; poll [`my_product_purchase`](Self::my_product_purchase) until
    /// the purchase is `paid`. A blank `billing_country` is omitted. Errors: 404
    /// `product_not_found` (unknown or inactive), 409 `already_owned`, 409
    /// `idempotency_key_reused` (same key, another product), 422 `redirect_url_not_allowed`,
    /// 422 `billing_country_not_supported` (the app restricts billing countries and
    /// `billing_country`, or the country on file when it is omitted, is missing or not
    /// allowed), 503 `products_upgrading`. Invalid arguments fail before any request.
    pub async fn purchase_product(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        product_key: &str,
        idempotency_key: &str,
        body: &ProductPurchaseRequest,
    ) -> Result<ProductPurchase> {
        validate_segment("product_key", product_key)?;
        validate_idempotency_key(idempotency_key)?;
        let body = ProductPurchaseRequest {
            redirect_url: body.redirect_url.trim().to_string(),
            billing_country: body
                .billing_country
                .as_deref()
                .map(str::trim)
                .filter(|country| !country.is_empty())
                .map(str::to_string),
        };
        if body.redirect_url.is_empty() {
            return Err(CopepodError::InvalidArgument(
                "redirect_url must not be empty".into(),
            ));
        }
        let response = self
            .auth_request(
                Method::POST,
                &format!(
                    "{}/products/{product_key}/purchase",
                    me_base(org_id, app_id, collection)
                ),
            )
            .await?
            .header("Idempotency-Key", idempotency_key)
            .json(&body)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// The caller's own product purchases, newest first, paged by `limit` and `offset`. The
    /// server defaults `limit` to 50 and caps it at 100.
    ///
    /// `GET .../auth/{collection}/me/product-purchases`. Use a client holding the app user's
    /// own token.
    pub async fn my_product_purchases(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<ProductPurchaseList> {
        let mut params: Vec<(&str, u32)> = Vec::new();
        if let Some(limit) = limit {
            params.push(("limit", limit));
        }
        if let Some(offset) = offset {
            params.push(("offset", offset));
        }
        let response = self
            .auth_request(
                Method::GET,
                &format!("{}/product-purchases", me_base(org_id, app_id, collection)),
            )
            .await?
            .query(&params)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// One of the caller's product purchases; 404 for another user's or an unknown id.
    ///
    /// `GET .../auth/{collection}/me/product-purchases/{purchase_id}`. Use a client holding
    /// the app user's own token.
    pub async fn my_product_purchase(
        &self,
        org_id: &str,
        app_id: &str,
        collection: &str,
        purchase_id: &str,
    ) -> Result<ProductPurchase> {
        validate_segment("purchase_id", purchase_id)?;
        self.get(&format!(
            "{}/product-purchases/{purchase_id}",
            me_base(org_id, app_id, collection)
        ))
        .await
    }

    /// One page of the app's product purchases, newest first, narrowed by `filter`.
    ///
    /// `GET .../apps/{app_id}/product-purchases`. Org admin only. Paging is by cursor: while
    /// [`AdminProductPurchaseList::next_cursor`] is `Some`, call again with the same filter and
    /// `filter.cursor` set to it; `None` marks the last page. `limit` defaults to 50 and is
    /// capped at 100. Errors: 400 `invalid_status`, `invalid_cursor` and `invalid_limit`.
    pub async fn list_product_purchases(
        &self,
        org_id: &str,
        app_id: &str,
        filter: &ProductPurchaseFilter,
    ) -> Result<AdminProductPurchaseList> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(user_id) = &filter.user_id {
            params.push(("user_id", user_id.clone()));
        }
        if let Some(product_id) = &filter.product_id {
            params.push(("product_id", product_id.clone()));
        }
        if let Some(status) = &filter.status {
            params.push(("status", status.clone()));
        }
        if let Some(limit) = filter.limit {
            params.push(("limit", limit.to_string()));
        }
        if let Some(cursor) = &filter.cursor {
            params.push(("cursor", cursor.clone()));
        }
        let response = self
            .auth_request(
                Method::GET,
                &format!("{}/product-purchases", app_base(org_id, app_id)),
            )
            .await?
            .query(&params)
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }

    /// Refund a product purchase in full; returns the purchase as the admin list shows it.
    ///
    /// `POST .../apps/{app_id}/product-purchases/{purchase_id}/refund`. Org admin only. No
    /// body is sent: a refund is always the whole price, in the purchase's own currency. Errors:
    /// 404 `purchase_not_found`, 409 `purchase_not_refundable` (no money held, or already
    /// refunded or charged back; a repeat after success is this too), 502 `refund_failed`
    /// (the provider refused; nothing changed), 503 `products_upgrading`. A bare 503 without
    /// that code means the provider's answer was unclear and the refund may exist: send the
    /// same request again.
    pub async fn refund_product_purchase(
        &self,
        org_id: &str,
        app_id: &str,
        purchase_id: &str,
    ) -> Result<AdminProductPurchase> {
        validate_segment("purchase_id", purchase_id)?;
        let response = self
            .auth_request(
                Method::POST,
                &format!(
                    "{}/product-purchases/{purchase_id}/refund",
                    app_base(org_id, app_id)
                ),
            )
            .await?
            .send()
            .await?;
        CopepodClient::handle_response_pub(response).await
    }
}
