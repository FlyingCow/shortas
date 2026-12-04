//! Resolving which workspace a request acts in when none is named.

use uuid::Uuid;

use crate::domain::entities::ApiError;
use crate::domain::traits::WorkspaceRepository;

/// The user's own personal (System) workspace, if it exists yet.
///
/// Only a System workspace the user *owns* counts: a user can be a member of
/// someone else's personal workspace (invitations do not exclude them), so
/// "any System workspace I belong to" is not enough. Returns `None` for a user
/// whose personal workspace has not been created yet (the dashboard creates it
/// in `POST /user/initialize`).
pub async fn personal_workspace_id(
    workspaces: &dyn WorkspaceRepository,
    user_id: &str,
) -> Result<Option<Uuid>, ApiError> {
    let owned: Vec<Uuid> = workspaces
        .list_memberships_by_user(user_id)
        .await?
        .into_iter()
        .filter(|m| m.role == "Owner")
        .map(|m| m.workspace_id)
        .collect();
    if owned.is_empty() {
        return Ok(None);
    }
    Ok(workspaces
        .list_by_user(user_id)
        .await?
        .into_iter()
        .find(|w| w.is_system() && owned.contains(&w.id))
        .map(|w| w.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::entities::{UserWorkspace, Workspace};
    use crate::domain::traits::MockWorkspaceRepository;

    fn workspace(kind: &str) -> Workspace {
        Workspace::new(format!("{kind} ws"), kind.to_string())
    }

    fn repo(workspaces: Vec<Workspace>, memberships: Vec<UserWorkspace>) -> MockWorkspaceRepository {
        let mut repo = MockWorkspaceRepository::new();
        repo.expect_list_by_user().returning(move |_| Ok(workspaces.clone()));
        repo.expect_list_memberships_by_user().returning(move |_| Ok(memberships.clone()));
        repo
    }

    #[tokio::test]
    async fn user_with_only_a_personal_workspace() {
        let personal = workspace("System");
        let repo = repo(
            vec![personal.clone()],
            vec![UserWorkspace::new("me".into(), personal.id, "Owner".into())],
        );
        assert_eq!(personal_workspace_id(&repo, "me").await.unwrap(), Some(personal.id));
    }

    #[tokio::test]
    async fn user_in_several_workspaces_gets_their_own_personal_one() {
        let mine = workspace("System");
        let someone_elses_personal = workspace("System");
        let team_i_own = workspace("User");
        let team_i_joined = workspace("User");
        // Someone else's personal workspace listed first, to catch "first System wins".
        let repo = repo(
            vec![someone_elses_personal.clone(), team_i_own.clone(), team_i_joined.clone(), mine.clone()],
            vec![
                UserWorkspace::new("me".into(), someone_elses_personal.id, "Member".into()),
                UserWorkspace::new("me".into(), team_i_own.id, "Owner".into()),
                UserWorkspace::new("me".into(), team_i_joined.id, "Admin".into()),
                UserWorkspace::new("me".into(), mine.id, "Owner".into()),
            ],
        );
        assert_eq!(personal_workspace_id(&repo, "me").await.unwrap(), Some(mine.id));
    }

    #[tokio::test]
    async fn user_without_a_personal_workspace_yet() {
        let joined = workspace("System");
        let repo = repo(
            vec![joined.clone()],
            vec![UserWorkspace::new("me".into(), joined.id, "Member".into())],
        );
        assert_eq!(personal_workspace_id(&repo, "me").await.unwrap(), None);

        let empty = repo_empty();
        assert_eq!(personal_workspace_id(&empty, "me").await.unwrap(), None);
    }

    fn repo_empty() -> MockWorkspaceRepository {
        let mut repo = MockWorkspaceRepository::new();
        repo.expect_list_memberships_by_user().returning(|_| Ok(vec![]));
        repo
    }
}
