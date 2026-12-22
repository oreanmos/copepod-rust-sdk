use crate::api::path::route;
use crate::client::CopepodClient;
use crate::error::Result;
use crate::models::{IamRole, ListResult, PolicyBinding, ServiceAccount, ServiceAccountCreated};

impl CopepodClient {
    // --- IAM Roles ---

    /// List IAM roles for an organization.
    pub async fn list_iam_roles(&self, org_id: &str) -> Result<ListResult<IamRole>> {
        self.get(&route!("api/platform/orgs/{org_id}/roles", org_id))
            .await
    }

    /// Create an IAM role.
    pub async fn create_iam_role(
        &self,
        org_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<IamRole> {
        self.post(&route!("api/platform/orgs/{org_id}/roles", org_id), body)
            .await
    }

    /// Get an IAM role.
    pub async fn get_iam_role(&self, org_id: &str, role_id: &str) -> Result<IamRole> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/roles/{role_id}",
            org_id,
            role_id
        ))
        .await
    }

    /// Update an IAM role.
    pub async fn update_iam_role(
        &self,
        org_id: &str,
        role_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<IamRole> {
        self.patch(
            &route!(
                "api/platform/orgs/{org_id}/roles/{role_id}",
                org_id,
                role_id
            ),
            body,
        )
        .await
    }

    /// Delete an IAM role.
    pub async fn delete_iam_role(&self, org_id: &str, role_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/roles/{role_id}",
            org_id,
            role_id
        ))
        .await
    }

    // --- Policy Bindings ---

    /// List policy bindings for an organization.
    pub async fn list_policy_bindings(&self, org_id: &str) -> Result<ListResult<PolicyBinding>> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/policy-bindings",
            org_id
        ))
        .await
    }

    /// Create a policy binding.
    pub async fn create_policy_binding(
        &self,
        org_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<PolicyBinding> {
        self.post(
            &route!("api/platform/orgs/{org_id}/policy-bindings", org_id),
            body,
        )
        .await
    }

    /// Delete a policy binding.
    pub async fn delete_policy_binding(&self, org_id: &str, binding_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/policy-bindings/{binding_id}",
            org_id,
            binding_id
        ))
        .await
    }

    // --- Service Accounts ---

    /// List service accounts for an organization.
    pub async fn list_service_accounts(&self, org_id: &str) -> Result<ListResult<ServiceAccount>> {
        self.get(&route!(
            "api/platform/orgs/{org_id}/service-accounts",
            org_id
        ))
        .await
    }

    /// Create a service account. The answer holds its API key, which is shown only here.
    pub async fn create_service_account(
        &self,
        org_id: &str,
        body: &impl serde::Serialize,
    ) -> Result<ServiceAccountCreated> {
        self.post(
            &route!("api/platform/orgs/{org_id}/service-accounts", org_id),
            body,
        )
        .await
    }

    /// Delete a service account.
    pub async fn delete_service_account(&self, org_id: &str, sa_id: &str) -> Result<()> {
        self.delete(&route!(
            "api/platform/orgs/{org_id}/service-accounts/{sa_id}",
            org_id,
            sa_id
        ))
        .await
    }
}
