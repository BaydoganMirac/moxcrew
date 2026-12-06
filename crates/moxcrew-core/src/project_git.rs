use crate::{
    providers,
    work::{array, find, text},
    Error, Host, Result,
};
use serde_json::{json, Value};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};

const PATCH_LIMIT: usize = 192 * 1024;
const LIST_LIMIT: usize = 16 * 1024;

pub(crate) fn require_project(payload: &Value, current: Option<&str>) -> Result<()> {
    if !payload["expectedProjectId"].is_null()
        && !current.is_some_and(|project| payload["expectedProjectId"] == project)
    {
        return Err(worktree_unavailable());
    }
    Ok(())
}

fn worktree_unavailable() -> Error {
    Error("PROJECT_GIT_WORKTREE_UNAVAILABLE".into())
}

impl Host {
    pub(crate) fn coding_replay_project(
        &self,
        work: &Value,
        command_id: &Value,
        work_id: &Value,
        action: &str,
    ) -> Result<Option<String>> {
        if command_id.is_string()
            && array(work, "receipts").iter().any(|receipt| {
                receipt["intentId"] == *command_id
                    && receipt["workItemId"] == *work_id
                    && receipt["outcome"] == "applied"
                    && receipt["commandType"] == action
            })
        {
            return self
                .store
                .subject_project("work", work_id.as_str().unwrap_or_default());
        }
        Ok(None)
    }

    pub(crate) fn validate_coding_scope(&self, action: &str, payload: &Value) -> Result<()> {
        if payload["expectedProjectId"].is_null() || action == "work_enqueue" {
            return Ok(());
        }
        let workspace = match action {
            "team_create" => text(payload, "workspaceId")?.to_owned(),
            "team_start" | "team_advance" => {
                let team = find(
                    &self.store.runtime_projections()?["teams"],
                    "teamId",
                    &payload["teamId"],
                )
                .ok_or_else(worktree_unavailable)?;
                require_project(
                    payload,
                    self.store
                        .subject_project("team", text(&team, "teamId")?)?
                        .as_deref(),
                )?;
                text(&team, "workspaceId")?.to_owned()
            }
            "work_start" => {
                let bundle = self.store.runtime_projections()?;
                if let Some(project) = self.coding_replay_project(
                    &bundle["work"],
                    &payload["commandId"],
                    &payload["workItemId"],
                    "start_work",
                )? {
                    return require_project(payload, Some(&project));
                }
                let item = find(&bundle["work"], "workItemId", &payload["workItemId"])
                    .ok_or_else(worktree_unavailable)?;
                require_project(
                    payload,
                    self.store
                        .subject_project("work", text(&item, "workItemId")?)?
                        .as_deref(),
                )?;
                let workspace = array(&bundle["workspaces"], "items")
                    .iter()
                    .find(|workspace| workspace["workingDirectory"] == item["workingDirectory"])
                    .ok_or_else(worktree_unavailable)?;
                text(workspace, "workspaceId")?.to_owned()
            }
            _ => return Err(worktree_unavailable()),
        };
        require_project(
            payload,
            self.store.workspace_project(&workspace)?.as_deref(),
        )
    }

    pub(crate) async fn project_git_read(&self, payload: &Value) -> Result<Value> {
        let project = text(payload, "projectId")?;
        let workspace = text(payload, "workspaceId")?;
        let directory = self.project_git_directory(project, workspace)?;
        let changes = tokio::time::timeout(Duration::from_secs(5), read_worktree(&directory))
            .await
            .map_err(|_| Error("PROJECT_GIT_TIMEOUT".into()))??;
        if self.project_git_directory(project, workspace)? != directory {
            return Err(Error("PROJECT_GIT_WORKTREE_UNAVAILABLE".into()));
        }
        Ok(json!({"reasonCode":"PROJECT_GIT_READ", "projectId":project,
            "workspaceId":workspace, "commandId":payload["commandId"], "changes":changes}))
    }

    fn project_git_directory(&self, project: &str, workspace: &str) -> Result<String> {
        let bundle = self.store.runtime_projections()?;
        let linked = bundle["projectMemory"]["projects"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|p| {
                p["projectId"] == project
                    && p["workspaceIds"]
                        .as_array()
                        .is_some_and(|ids| ids.contains(&json!(workspace)))
            });
        if linked {
            if let Some(path) = bundle["workspaces"]["items"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|w| w["workspaceId"] == workspace)
                .and_then(|w| w["workingDirectory"].as_str())
            {
                return Ok(path.to_owned());
            }
        }
        Err(worktree_unavailable())
    }
}

fn git(directory: &str) -> Command {
    let mut command = Command::new("git");
    // Inherited Git routing/config from an editor or shell must never select another repository.
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(key);
        }
    }
    command
        .current_dir(directory)
        .args([
            "--no-pager",
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
        ])
        .args(["-c", "core.quotePath=false", "-c", "protocol.allow=never"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

async fn capture(mut command: Command, limit: usize) -> Result<(Vec<u8>, bool, Option<i32>)> {
    let error = |_| Error("PROJECT_GIT_UNAVAILABLE".into());
    let mut child = command.spawn().map_err(error)?;
    let mut bytes = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(error)?;
    if bytes.len() > limit {
        child.kill().await.map_err(error)?;
        bytes.truncate(limit);
        return Ok((bytes, true, None));
    }
    Ok((bytes, false, child.wait().await.map_err(error)?.code()))
}

async fn read_worktree(directory: &str) -> Result<Value> {
    let unavailable = || Error("PROJECT_GIT_UNAVAILABLE".into());
    let canonical = tokio::fs::canonicalize(directory)
        .await
        .map_err(|_| unavailable())?;
    if canonical != Path::new(directory) {
        return Err(unavailable());
    }
    let root = providers::validate_workspace_for_registration(directory)
        .await
        .map_err(Error)?;
    if root != directory {
        return Err(unavailable());
    }
    let (root, _, code) = capture(
        {
            let mut cmd = git(directory);
            cmd.args(["rev-parse", "--show-toplevel"]);
            cmd
        },
        LIST_LIMIT,
    )
    .await?;
    // Git may spell the same absolute directory differently on Windows.
    let root = std::str::from_utf8(&root)
        .map_err(|_| unavailable())?
        .trim_end_matches(['\r', '\n']);
    if code != Some(0)
        || tokio::fs::canonicalize(root)
            .await
            .map_err(|_| unavailable())?
            != canonical
    {
        return Err(unavailable());
    }
    let ((branch, _, branch_code), (_, _, head_code), (config, _, config_code)) = tokio::try_join!(
        capture(
            {
                let mut cmd = git(directory);
                cmd.args(["symbolic-ref", "--quiet", "--short", "HEAD"]);
                cmd
            },
            LIST_LIMIT
        ),
        capture(
            {
                let mut cmd = git(directory);
                cmd.args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
                cmd
            },
            LIST_LIMIT
        ),
        capture(
            {
                let mut cmd = git(directory);
                cmd.args([
                    "config",
                    "--null",
                    "--name-only",
                    "--get-regexp",
                    "^filter\\..*\\.(clean|process|required)$",
                ]);
                cmd
            },
            LIST_LIMIT
        ),
    )?;
    if !matches!(branch_code, Some(0 | 1))
        || !matches!(head_code, Some(0 | 1))
        || !matches!(config_code, Some(0 | 1))
    {
        return Err(unavailable());
    }
    let branch = String::from_utf8_lossy(&branch)
        .trim_end_matches(['\r', '\n'])
        .to_owned();
    let mut diff = git(directory);
    // Disable configured filters before diffing working-tree files. --no-textconv
    // and --no-ext-diff alone do not prevent Git from running a clean filter.
    for key in std::str::from_utf8(&config)
        .map_err(|_| unavailable())?
        .split_terminator('\0')
    {
        if key
            .rsplit_once('.')
            .is_some_and(|(_, field)| field == "required")
        {
            diff.args(["-c", &format!("{key}=false")]);
        } else {
            diff.args(["-c", &format!("{key}=")]);
        }
    }
    diff.args([
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--no-renames",
        "--ignore-submodules=all",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--patch",
    ]);
    if head_code == Some(0) {
        diff.arg("HEAD");
    } else {
        diff.arg("--cached");
    }
    diff.arg("--");
    let mut untracked = git(directory);
    untracked.args(["ls-files", "--others", "--exclude-standard", "-z", "--"]);
    let ((patch, patch_truncated, patch_code), (untracked, list_truncated, list_code)) =
        tokio::try_join!(capture(diff, PATCH_LIMIT), capture(untracked, LIST_LIMIT))?;
    if (!patch_truncated && patch_code != Some(0)) || (!list_truncated && list_code != Some(0)) {
        return Err(unavailable());
    }
    let untracked: Vec<_> = untracked
        .split_inclusive(|b| *b == 0)
        .filter_map(|path| path.strip_suffix(&[0]))
        .map(String::from_utf8_lossy)
        .collect();
    Ok(
        json!({"branch":branch, "patch":String::from_utf8_lossy(&patch), "untracked":untracked,
        "truncated":patch_truncated || list_truncated, "stagedOnly":head_code != Some(0)}),
    )
}
