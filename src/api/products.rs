//! One-off products (multi-app-products): the admin catalogue and purchases (platform bearer)
//! and the app user's `me/products*` routes (app-user bearer).
//!
//! RED STUB (S5): every body is `unimplemented!`; the contract tests in `tests/products.rs`
//! state what they must do.

use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{
    AdminProductPurchase, AdminProductPurchaseList, MyProduct, Product, ProductCreate,
    ProductPurchase, ProductPurchaseFilter, ProductPurchaseList, ProductPurchaseRequest,
    ProductUpdate,
};

impl CopepodClient {
    /// `GET .../apps/{app_id}/products`: the catalogue, active and inactive (platform bearer).
    pub async fn list_products(&self, _org_id: &str, _app_id: &str) -> Result<Vec<Product>> {
        unimplemented!("multi-app-products S5")
    }

    /// `POST .../apps/{app_id}/products`: create a product (201).
    pub async fn create_product(
        &self,
        _org_id: &str,
        _app_id: &str,
        _body: &ProductCreate,
    ) -> Result<Product> {
        unimplemented!("multi-app-products S5")
    }

    /// `PATCH .../apps/{app_id}/products/{product_id}`: send only the fields that are set.
    pub async fn update_product(
        &self,
        _org_id: &str,
        _app_id: &str,
        _product_id: &str,
        _body: &ProductUpdate,
    ) -> Result<Product> {
        unimplemented!("multi-app-products S5")
    }

    /// `DELETE .../apps/{app_id}/products/{product_id}` (204).
    pub async fn delete_product(
        &self,
        _org_id: &str,
        _app_id: &str,
        _product_id: &str,
    ) -> Result<()> {
        unimplemented!("multi-app-products S5")
    }

    /// `GET .../auth/{collection}/me/products` (app-user bearer).
    pub async fn list_my_products(
        &self,
        _org_id: &str,
        _app_id: &str,
        _collection: &str,
    ) -> Result<Vec<MyProduct>> {
        unimplemented!("multi-app-products S5")
    }

    /// `POST .../auth/{collection}/me/products/{key}/purchase` with an `Idempotency-Key`.
    pub async fn purchase_product(
        &self,
        _org_id: &str,
        _app_id: &str,
        _collection: &str,
        _product_key: &str,
        _idempotency_key: &str,
        _body: &ProductPurchaseRequest,
    ) -> Result<ProductPurchase> {
        unimplemented!("multi-app-products S5")
    }

    /// `GET .../auth/{collection}/me/product-purchases?limit&offset`.
    pub async fn my_product_purchases(
        &self,
        _org_id: &str,
        _app_id: &str,
        _collection: &str,
        _limit: Option<u32>,
        _offset: Option<u32>,
    ) -> Result<ProductPurchaseList> {
        unimplemented!("multi-app-products S5")
    }

    /// `GET .../auth/{collection}/me/product-purchases/{purchase_id}`.
    pub async fn my_product_purchase(
        &self,
        _org_id: &str,
        _app_id: &str,
        _collection: &str,
        _purchase_id: &str,
    ) -> Result<ProductPurchase> {
        unimplemented!("multi-app-products S5")
    }

    /// `GET .../apps/{app_id}/product-purchases` (platform bearer, org admin).
    pub async fn list_product_purchases(
        &self,
        _org_id: &str,
        _app_id: &str,
        _filter: &ProductPurchaseFilter,
    ) -> Result<AdminProductPurchaseList> {
        unimplemented!("multi-app-products S5")
    }

    /// `POST .../apps/{app_id}/product-purchases/{purchase_id}/refund`, no body.
    pub async fn refund_product_purchase(
        &self,
        _org_id: &str,
        _app_id: &str,
        _purchase_id: &str,
    ) -> Result<AdminProductPurchase> {
        unimplemented!("multi-app-products S5")
    }
}
