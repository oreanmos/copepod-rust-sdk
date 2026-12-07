//! One-off product shapes (multi-app-products): the admin catalogue, the app user's
//! `me/products*` routes and the admin purchase list.
//!
//! RED STUB (S5): fields only, no serde refinements yet. The implementation adds the serde
//! attributes the contract tests state (optional fields defaulted, partial update, flatten).

use serde::{Deserialize, Serialize};

/// One feature a product grants its owner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductGrant {
    pub feature_key: String,
    pub value: String,
}

/// A one-off product an app sells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Product {
    pub id: String,
    pub key: String,
    pub name: String,
    pub description: String,
    pub price_minor: i64,
    pub currency: String,
    pub grants: Vec<ProductGrant>,
    pub active: bool,
    pub created: String,
    pub updated: String,
}

/// An entry of `GET me/products`: the product plus whether the caller owns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyProduct {
    pub product: Product,
    pub owned: bool,
}

/// Body of `POST /products`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductCreate {
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub price_minor: i64,
    pub currency: String,
    pub grants: Vec<ProductGrant>,
    pub active: Option<bool>,
}

/// Body of `PATCH /products/{id}`: only the fields that are set are sent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProductUpdate {
    pub key: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub price_minor: Option<i64>,
    pub currency: Option<String>,
    pub grants: Option<Vec<ProductGrant>>,
    pub active: Option<bool>,
}

/// Body of `POST me/products/{key}/purchase`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductPurchaseRequest {
    pub redirect_url: String,
    pub billing_country: Option<String>,
}

/// A purchase of a product.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductPurchase {
    pub id: String,
    pub product_id: String,
    pub product_key: String,
    pub name: String,
    pub price_minor: i64,
    pub currency: String,
    /// `pending`, `paid`, `failed`, `expired`, `cancelled`, `refunded` or `charged_back`.
    pub status: String,
    pub checkout_url: Option<String>,
    pub paid_at: Option<String>,
    pub refunded_at: Option<String>,
    pub created: String,
}

/// `GET me/product-purchases`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductPurchaseList {
    pub items: Vec<ProductPurchase>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

/// A purchase as the org admin sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminProductPurchase {
    pub purchase: ProductPurchase,
    pub user_id: String,
    pub user_erased: bool,
    pub refundable: bool,
}

/// `GET product-purchases`: one page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminProductPurchaseList {
    pub items: Vec<AdminProductPurchase>,
    pub total: i64,
    pub limit: i64,
    pub next_cursor: Option<String>,
}

/// Filters and paging of `GET product-purchases`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProductPurchaseFilter {
    pub user_id: Option<String>,
    pub product_id: Option<String>,
    pub status: Option<String>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}
