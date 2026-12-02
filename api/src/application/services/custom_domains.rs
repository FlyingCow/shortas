//! Adding a custom domain on behalf of a user.

use crate::application::dto::CreateDomainDto;
use crate::application::services::domain_challenge::{normalize_domain_name, txt_challenge_value};
use uuid::Uuid;

use crate::domain::entities::{ApiError, OutboxMessage, Result, RouteDomain};
use crate::domain::traits::{DomainRepository, OutboxRepository};

/// Create a user's custom domain.
///
/// The name is normalized before the duplicate check and storage. The TXT
/// challenge value is computed from the name and `owner_email` and stored;
/// the email itself is not stored. Fails when the user has no email, since
/// the value could not stay the same across re-adds without it.
///
/// `limit` is the owner's `custom_domains` entitlement (`None` = unlimited);
/// it is checked in the same transaction as the insert.
pub async fn create_user_domain(
    domains: &dyn DomainRepository,
    dto: CreateDomainDto,
    owner_id: &str,
    owner_email: Option<&str>,
    txt_secret: &str,
    limit: Option<u64>,
) -> Result<RouteDomain> {
    let email = owner_email.map(str::trim).filter(|e| !e.is_empty()).ok_or_else(|| {
        ApiError::validation("Your account has no email address, which is required to add a custom domain")
    })?;

    let name = normalize_domain_name(&dto.name);
    if name.is_empty() {
        return Err(ApiError::validation("Domain name is required"));
    }

    if domains.name_exists(&name).await? {
        return Err(ApiError::conflict("Domain already exists"));
    }

    let mut domain = dto.to_entity(owner_id);
    domain.name = name;
    domain.txt_challenge_value = Some(txt_challenge_value(txt_secret, &domain.name, email));

    domains.create_limited(&domain, limit).await
}

/// Delete a domain and queue its removal from domain-verifier, so it is no
/// longer checked and the same name can be registered again.
pub async fn delete_user_domain(
    domains: &dyn DomainRepository,
    outbox: &dyn OutboxRepository,
    id: Uuid,
) -> Result<()> {
    domains.delete(id).await?;
    outbox.create(&OutboxMessage::remove_domain_verification(id)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::ErrorCode;
    use crate::domain::entities::OutboxMessageType;
    use crate::domain::traits::{MockDomainRepository, MockOutboxRepository};
    use std::sync::{Arc, Mutex};

    const SECRET: &str = "secret";

    fn dto(name: &str) -> CreateDomainDto {
        serde_json::from_value(serde_json::json!({ "name": name })).unwrap()
    }

    /// A repository holding `existing` names; returns it and the created domains.
    fn repo(existing: &[&str]) -> (MockDomainRepository, Arc<Mutex<Vec<RouteDomain>>>) {
        let existing: Vec<String> = existing.iter().map(|s| s.to_string()).collect();
        let created = Arc::new(Mutex::new(Vec::new()));
        let mut repo = MockDomainRepository::new();
        repo.expect_name_exists()
            .returning(move |name| Ok(existing.iter().any(|e| e.eq_ignore_ascii_case(name))));
        let c = created.clone();
        repo.expect_create_limited().returning(move |d, _| {
            c.lock().unwrap().push(d.clone());
            Ok(d.clone())
        });
        (repo, created)
    }

    #[tokio::test]
    async fn stores_normalized_name_and_challenge_value() {
        let (repo, created) = repo(&[]);
        let domain = create_user_domain(&repo, dto("Go.Example.com."), "u1", Some("a@example.com"), SECRET, None)
            .await
            .unwrap();

        assert_eq!(domain.name, "go.example.com");
        assert_eq!(domain.owner_id, "u1");
        assert_eq!(
            domain.txt_challenge_value.as_deref(),
            Some(txt_challenge_value(SECRET, "go.example.com", "a@example.com").as_str())
        );
        assert_eq!(created.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn same_email_gets_same_value_for_a_different_account() {
        let (repo, _) = repo(&[]);
        let first = create_user_domain(&repo, dto("go.example.com"), "u1", Some("a@example.com"), SECRET, None)
            .await
            .unwrap();
        let second = create_user_domain(&repo, dto("go.example.com"), "u2", Some("a@example.com"), SECRET, None)
            .await
            .unwrap();
        assert_eq!(first.txt_challenge_value, second.txt_challenge_value);
    }

    #[tokio::test]
    async fn passes_the_plan_limit_to_the_repository() {
        let mut repo = MockDomainRepository::new();
        repo.expect_name_exists().returning(|_| Ok(false));
        repo.expect_create_limited()
            .withf(|_, limit| *limit == Some(3))
            .times(1)
            .returning(|d, _| Ok(d.clone()));
        create_user_domain(&repo, dto("go.example.com"), "u1", Some("a@example.com"), SECRET, Some(3))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn rejects_user_without_email() {
        for email in [None, Some(""), Some("  ")] {
            let (repo, created) = repo(&[]);
            let err = create_user_domain(&repo, dto("go.example.com"), "u1", email, SECRET, None)
                .await
                .unwrap_err();
            assert_eq!(err.code, ErrorCode::ValidationError);
            assert_eq!(err.code.status_code(), 400);
            assert!(created.lock().unwrap().is_empty());
        }
    }

    #[tokio::test]
    async fn rejects_another_form_of_an_existing_name() {
        let (repo, created) = repo(&["shortas.space"]);
        let err = create_user_domain(&repo, dto("Shortas.Space."), "u1", Some("a@example.com"), SECRET, None)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Conflict);
        assert!(created.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn rejects_empty_name() {
        let (repo, created) = repo(&[]);
        let err = create_user_domain(&repo, dto(" . "), "u1", Some("a@example.com"), SECRET, None)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
        assert!(created.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn does_not_store_the_email() {
        let (repo, _) = repo(&[]);
        let domain = create_user_domain(&repo, dto("go.example.com"), "u1", Some("a@example.com"), SECRET, None)
            .await
            .unwrap();
        let stored = serde_json::to_string(&domain).unwrap();
        assert!(!stored.contains("a@example.com"));
    }

    #[tokio::test]
    async fn delete_queues_removal_from_domain_verifier() {
        let id = Uuid::new_v4();
        let mut domains = MockDomainRepository::new();
        domains.expect_delete().withf(move |d| *d == id).times(1).returning(|_| Ok(()));
        let queued = Arc::new(Mutex::new(Vec::new()));
        let q = queued.clone();
        let mut outbox = MockOutboxRepository::new();
        outbox.expect_create().returning(move |m| {
            q.lock().unwrap().push(m.clone());
            Ok(m.clone())
        });

        delete_user_domain(&domains, &outbox, id).await.unwrap();

        let queued = queued.lock().unwrap();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].message_type, OutboxMessageType::RemoveDomainVerification);
        assert_eq!(queued[0].payload["domain_id"], id.to_string());
        assert_eq!(queued[0].max_retries, i32::MAX);
    }

    #[tokio::test]
    async fn failed_delete_queues_nothing() {
        let mut domains = MockDomainRepository::new();
        domains.expect_delete().returning(|_| Err(ApiError::internal("db down")));
        let outbox = MockOutboxRepository::new();
        assert!(delete_user_domain(&domains, &outbox, Uuid::new_v4()).await.is_err());
    }
}
