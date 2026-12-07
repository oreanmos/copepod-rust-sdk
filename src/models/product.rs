//! One-off product shapes (multi-app-products): the admin catalogue, the app user's
//! `me/products*` routes and the admin purchase list. Money is integer minor units of the
//! product's `currency`; timestamps are RFC 3339 strings, as the server sends them.

use serde::{Deserialize, Serialize};

/// One feature a product grants its owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductGrant {
    /// Key of a user-scoped feature definition of the app.
    pub feature_key: String,
    /// The granted value: `"true"` for a boolean feature, `"unlimited"` or a number of 0 or
    /// more for a numeric one.
    pub value: String,
}

/// A one-off product an app sells: bought once, kept by the buyer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    /// Product id, as used by [`CopepodClient::update_product`](crate::CopepodClient::update_product).
    pub id: String,
    /// Stable key, as used by [`CopepodClient::purchase_product`](crate::CopepodClient::purchase_product).
    pub key: String,
    /// Display name. Plain text: render it as text, never as HTML or markdown.
    pub name: String,
    /// Display text, `""` when none was given (also when an older server omits it). Plain text.
    #[serde(default)]
    pub description: String,
    /// Price in minor units of `currency`.
    pub price_minor: i64,
    /// `GBP` or `EUR`.
    pub currency: String,
    /// The features the product grants its owner.
    pub grants: Vec<ProductGrant>,
    /// Whether the product is on sale. An inactive product stays with its owners.
    pub active: bool,
    /// Creation time.
    pub created: String,
    /// Last update time.
    pub updated: String,
}

/// An entry of `GET me/products`: the product's fields next to whether the caller owns it.
///
/// The server sends one flat object, so the product is flattened on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyProduct {
    /// The product, with its grants.
    #[serde(flatten)]
    pub product: Product,
    /// Whether the caller has a `paid` purchase of it. A refunded or charged-back purchase
    /// does not count.
    pub owned: bool,
}

/// Body of `POST .../products`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductCreate {
    /// `^[a-z0-9][a-z0-9-]{0,47}$`, unique per app.
    pub key: String,
    /// 1-80 characters of plain text.
    pub name: String,
    /// At most 500 characters of plain text; `None` is stored as `""` and not sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// An integer from 50 to 1000000.
    pub price_minor: i64,
    /// `GBP` or `EUR`.
    pub currency: String,
    /// 1-10 grants, no feature twice.
    pub grants: Vec<ProductGrant>,
    /// Whether the product is on sale; `None` is not sent and the server defaults to `true`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
}

/// Body of `PATCH .../products/{product_id}`: only the fields that are `Some` are sent, and an
/// omitted field keeps its stored value.
///
/// Once anyone has started a purchase of the product, `key`, `currency` and `grants` are fixed:
/// a patch carrying any of them is refused 409 `product_has_purchases` and changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProductUpdate {
    /// New key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// New name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// New description. `Some("")` clears it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// New price in minor units. Purchases already started keep the price they were made at.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_minor: Option<i64>,
    /// New currency.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// New grants, replacing the old ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grants: Option<Vec<ProductGrant>>,
    /// Put the product on or off sale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
}

/// Body of `POST me/products/{key}/purchase`. The price always comes from the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductPurchaseRequest {
    /// Where the payment provider sends the buyer back: HTTPS, in the app's redirect origins.
    pub redirect_url: String,
    /// ISO 3166 country of the buyer, for apps that restrict billing countries. Blank is not
    /// sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub billing_country: Option<String>,
}

/// A purchase of a product, as the buyer sees it. Name, price and currency are what the product
/// was when it was bought, whatever the catalogue says now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductPurchase {
    /// Purchase id.
    pub id: String,
    /// Id of the product bought.
    pub product_id: String,
    /// Key of the product bought.
    pub product_key: String,
    /// Product name at purchase time.
    pub name: String,
    /// Price paid in minor units of `currency`.
    pub price_minor: i64,
    /// Currency at purchase time.
    pub currency: String,
    /// `pending`, `paid`, `failed`, `expired`, `cancelled`, `refunded` or `charged_back`.
    /// A string, so a status added later still decodes. Only `paid` is owned.
    pub status: String,
    /// Where the buyer pays; present while the purchase is `pending` and has a payment.
    #[serde(default)]
    pub checkout_url: Option<String>,
    /// When the payment arrived.
    #[serde(default)]
    pub paid_at: Option<String>,
    /// When the purchase was refunded.
    #[serde(default)]
    pub refunded_at: Option<String>,
    /// When the purchase was started.
    pub created: String,
}

/// `GET me/product-purchases`: the caller's own purchases, newest first, paged by offset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductPurchaseList {
    /// This page.
    pub items: Vec<ProductPurchase>,
    /// Purchases of the caller in all.
    pub total: i64,
    /// Page size the server used (default 50, at most 100).
    pub limit: i64,
    /// Offset of this page.
    pub offset: i64,
}

/// A purchase as the org admin sees it: the buyer's view plus who bought it. Flattened on the
/// wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminProductPurchase {
    /// The purchase.
    #[serde(flatten)]
    pub purchase: ProductPurchase,
    /// The buyer's user id.
    pub user_id: String,
    /// `true` once the buyer was erased; the purchase stays listed as a billing record.
    pub user_erased: bool,
    /// Whether a refund would be attempted now (money was taken and nothing went back). The
    /// payment provider is asked first and can still refuse.
    pub refundable: bool,
}

/// `GET .../product-purchases`: one page, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminProductPurchaseList {
    /// This page.
    pub items: Vec<AdminProductPurchase>,
    /// Purchases matching the filters in all.
    pub total: i64,
    /// Page size the server used (default 50, at most 100).
    pub limit: i64,
    /// Opaque cursor of the next page, `None` on the last page. Pass it back as
    /// [`ProductPurchaseFilter::cursor`] with the same filters.
    #[serde(default)]
    pub next_cursor: Option<String>,
}

/// Filters and paging of `GET .../product-purchases`. Unset fields are not sent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProductPurchaseFilter {
    /// Only this buyer's purchases.
    pub user_id: Option<String>,
    /// Only purchases of this product id.
    pub product_id: Option<String>,
    /// Only this status (see [`ProductPurchase::status`]); an unknown one is 400
    /// `invalid_status`.
    pub status: Option<String>,
    /// Page size, from 1 to 100 (the server's default is 50; 0 is 400 `invalid_limit`).
    pub limit: Option<u32>,
    /// The previous page's [`AdminProductPurchaseList::next_cursor`].
    pub cursor: Option<String>,
}
