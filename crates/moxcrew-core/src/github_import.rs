use crate::{
    providers,
    work::{array, text},
    Error, Host, Result,
};
use serde_json::{json, Value};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command};

const PAGE_SIZE: usize = 25;
const OUTPUT_LIMIT: u64 = 2 * 1024 * 1024;

pub(crate) struct GithubCli {
    gh: PathBuf,
    git: PathBuf,
}

impl Default for GithubCli {
    fn default() -> Self {
        Self {
            gh: providers::discover("gh"),
            git: providers::discover("git"),
        }
    }
}

fn error(code: &str) -> Error {
    Error(code.into())
}

fn repository_name(full_name: &str) -> Result<(&str, &str)> {
    let invalid = || error("GITHUB_REPOSITORY_INVALID");
    let (owner, repo) = full_name.split_once('/').ok_or_else(invalid)?;
    if owner.is_empty()
        || owner.len() > 39
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || !owner.as_bytes()[0].is_ascii_alphanumeric()
        || repo.is_empty()
        || repo.len() > 100
        || repo == "."
        || repo == ".."
        || repo.ends_with('.')
        || !repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || repo.eq_ignore_ascii_case(".git")
    {
        return Err(invalid());
    }
    Ok((owner, repo))
}

fn positive_id(value: &Value) -> Option<u64> {
    value.as_u64().filter(|id| *id > 0)
}

fn repository(value: &Value) -> Option<Value> {
    let name = value["full_name"].as_str()?;
    repository_name(name).ok()?;
    Some(
        json!({"id":positive_id(&value["id"])? ,"name":name,"private":value["private"].as_bool()?}),
    )
}

fn process(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1");
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    command
}

async fn capture(mut command: Command, limit: u64, missing: &str, failed: &str) -> Result<Vec<u8>> {
    let mut child = command.spawn().map_err(|e| {
        error(if e.kind() == ErrorKind::NotFound {
            missing
        } else {
            failed
        })
    })?;
    let mut output = Vec::new();
    child
        .stdout
        .take()
        .ok_or_else(|| error(failed))?
        .take(limit + 1)
        .read_to_end(&mut output)
        .await
        .map_err(|_| error(failed))?;
    if output.len() as u64 > limit {
        let _ = child.kill().await;
        return Err(error("GITHUB_RESPONSE_TOO_LARGE"));
    }
    if !child.wait().await.map_err(|_| error(failed))?.success() {
        return Err(error(failed));
    }
    Ok(output)
}

impl GithubCli {
    async fn api(&self, endpoint: &str, failure: &str) -> Result<Value> {
        let mut cmd = process(&self.gh);
        cmd.args([
            "api",
            "--hostname",
            "github.com",
            "--method",
            "GET",
            "--",
            endpoint,
        ]);
        let output = tokio::time::timeout(
            Duration::from_secs(12),
            capture(cmd, OUTPUT_LIMIT, "GITHUB_CLI_NOT_FOUND", failure),
        )
        .await
        .map_err(|_| error("GITHUB_REQUEST_TIMEOUT"))??;
        serde_json::from_slice(&output).map_err(|_| error("GITHUB_RESPONSE_INVALID"))
    }

    async fn account(&self) -> Result<Value> {
        let payload = self.api("user", "GITHUB_ACCOUNT_UNAVAILABLE").await?;
        let id = positive_id(&payload["id"]).ok_or_else(|| error("GITHUB_RESPONSE_INVALID"))?;
        let login = payload["login"]
            .as_str()
            .filter(|name| {
                !name.is_empty()
                    && name.len() <= 39
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
            .ok_or_else(|| error("GITHUB_RESPONSE_INVALID"))?;
        Ok(json!({"id":id,"login":login}))
    }

    async fn repositories(&self, project: &Value, command: &Value, page: u64) -> Result<Value> {
        let account = self.account().await?;
        let response = self.api(&format!("user/repos?affiliation=owner%2Ccollaborator%2Corganization_member&sort=updated&per_page={PAGE_SIZE}&page={page}"), "GITHUB_REPOSITORIES_UNAVAILABLE").await?;
        let repos = response
            .as_array()
            .filter(|repos| repos.len() <= PAGE_SIZE)
            .ok_or_else(|| error("GITHUB_RESPONSE_INVALID"))?;
        if self.account().await? != account {
            return Err(error("GITHUB_ACCOUNT_CHANGED"));
        }
        Ok(
            json!({"reasonCode":"GITHUB_REPOSITORIES_READ","projectId":project,"commandId":command,
            "account":account,"page":page,"hasNext":repos.len()==PAGE_SIZE && page<100,
            "repositories":repos.iter().filter_map(repository).collect::<Vec<_>>()}),
        )
    }

    fn git(&self, directory: &Path) -> Command {
        let mut command = process(&self.git);
        for (key, _) in std::env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                command.env_remove(key);
            }
        }
        if let Some(gh_dir) = self.gh.parent().filter(|dir| dir.is_absolute()) {
            let inherited = std::env::var_os("PATH").unwrap_or_default();
            if let Ok(path) = std::env::join_paths(
                std::iter::once(gh_dir.to_owned()).chain(std::env::split_paths(&inherited)),
            ) {
                command.env("PATH", path);
            }
        }
        command
            .current_dir(directory)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .env("GIT_TERMINAL_PROMPT", "0")
            .args([
                "--no-optional-locks",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "protocol.allow=never",
                "-c",
                "protocol.https.allow=always",
            ]);
        command
    }

    async fn verify_checkout(&self, path: &Path, expected: &str) -> Result<()> {
        let conflict = || error("GITHUB_DESTINATION_OCCUPIED");
        let metadata = tokio::fs::symlink_metadata(path)
            .await
            .map_err(|_| conflict())?;
        let git = tokio::fs::symlink_metadata(path.join(".git"))
            .await
            .map_err(|_| conflict())?;
        if !metadata.is_dir()
            || !git.is_dir()
            || tokio::fs::canonicalize(path)
                .await
                .map_err(|_| conflict())?
                != path
            || tokio::fs::canonicalize(path.join(".git"))
                .await
                .map_err(|_| conflict())?
                != path.join(".git")
        {
            return Err(conflict());
        }
        let mut root_command = self.git(path);
        root_command.args(["rev-parse", "--show-toplevel"]);
        let root = capture(
            root_command,
            8192,
            "GITHUB_GIT_NOT_FOUND",
            "GITHUB_DESTINATION_OCCUPIED",
        )
        .await?;
        let root = std::str::from_utf8(&root)
            .map_err(|_| conflict())?
            .trim_end_matches(['\r', '\n']);
        if tokio::fs::canonicalize(root)
            .await
            .map_err(|_| conflict())?
            != path
        {
            return Err(conflict());
        }
        let mut command = self.git(path);
        command.args([
            "config",
            "--local",
            "--no-includes",
            "--get",
            "remote.origin.url",
        ]);
        let url = capture(
            command,
            2048,
            "GITHUB_GIT_NOT_FOUND",
            "GITHUB_DESTINATION_OCCUPIED",
        )
        .await?;
        let url = std::str::from_utf8(&url)
            .map_err(|_| conflict())?
            .trim_end_matches(['\r', '\n']);
        if !url.eq_ignore_ascii_case(expected)
            && !expected
                .strip_suffix(".git")
                .is_some_and(|remote| url.eq_ignore_ascii_case(remote))
        {
            return Err(conflict());
        }
        Ok(())
    }

    async fn checkout(&self, parent: &Path, path: &Path, repo_name: &str) -> Result<()> {
        let url = format!("https://github.com/{repo_name}.git");
        match tokio::fs::create_dir(path).await {
            Ok(()) => {
                let mut command = self.git(parent);
                // Scope authentication to GitHub HTTPS using GitHub CLI. The clone starts
                // with empty Git templates and leaves recursive submodules disabled.
                command
                    .args([
                        "-c",
                        "credential.helper=",
                        "-c",
                        "credential.https://github.com.helper=!gh auth git-credential",
                        "clone",
                        "--quiet",
                        "--no-recurse-submodules",
                        "--template=",
                        "--",
                        &url,
                    ])
                    .arg(path);
                capture(command, 4096, "GITHUB_GIT_NOT_FOUND", "GITHUB_CLONE_FAILED").await?;
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(_) => return Err(error("GITHUB_DESTINATION_UNAVAILABLE")),
        }
        self.verify_checkout(path, &url).await
    }
}

fn import_deadline(payload: &Value) -> Result<()> {
    let invalid = || error("GITHUB_REQUEST_INVALID");
    let id = text(payload, "commandId")?
        .strip_prefix("cmd:")
        .ok_or_else(invalid)?;
    uuid::Uuid::parse_str(id).map_err(|_| invalid())?;
    let date = |field| -> Result<_> {
        let value = text(payload, field)?;
        let date = chrono::DateTime::parse_from_rfc3339(value).map_err(|_| invalid())?;
        if date
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            != value
        {
            return Err(invalid());
        }
        Ok(date)
    };
    let created = date("createdAt")?;
    let expires = date("expiresAt")?;
    let now = chrono::Utc::now();
    if expires <= now {
        return Err(error("COMMAND_EXPIRED"));
    }
    if created > now + chrono::Duration::seconds(60)
        || expires <= created
        || (expires - created) > chrono::Duration::minutes(5)
    {
        return Err(invalid());
    }
    Ok(())
}

impl Host {
    fn github_project(&self, project_id: &Value) -> Result<Value> {
        if !project_id.is_string() {
            return Err(error("PROJECT_NOT_FOUND"));
        }
        let bundle = self.store.runtime_projections()?;
        array(&bundle["projectMemory"], "projects")
            .iter()
            .find(|p| p["projectId"] == *project_id)
            .cloned()
            .ok_or_else(|| error("PROJECT_NOT_FOUND"))
    }

    pub(crate) async fn github_repositories_read(
        &self,
        payload: &Value,
        cli: &GithubCli,
    ) -> Result<Value> {
        self.github_project(&payload["projectId"])?;
        let page = payload["page"]
            .as_u64()
            .filter(|page| (1..=100).contains(page))
            .ok_or_else(|| error("GITHUB_REQUEST_INVALID"))?;
        cli.repositories(&payload["projectId"], &payload["commandId"], page)
            .await
    }

    fn check_github_command_scope(
        &self,
        payload: &Value,
        working: &str,
        workspace: Option<&Value>,
    ) -> Result<()> {
        self.store
            .transaction(|events| {
                for event in events {
                    let fact = &event["payload"];
                    let intent = &fact["intent"];
                    if event["type"] == "workspace.command.requested"
                        && intent["intentId"] == payload["commandId"]
                    {
                        if intent["type"] != "register_workspace"
                            || intent["payload"]["workspace"]["workingDirectory"] != working
                            || intent["createdAt"] != payload["createdAt"]
                            || intent["expiresAt"] != payload["expiresAt"]
                        {
                            return Err(error("IDEMPOTENCY_KEY_REUSED"));
                        }
                    } else if event["type"] == "project.command.requested"
                        && fact["commandId"] == payload["commandId"]
                        && (fact["action"] != "project_link_workspace"
                            || fact["payload"]["projectId"] != payload["projectId"]
                            || fact["payload"]["expectedProjectRevision"]
                                != payload["expectedProjectRevision"]
                            || !workspace.is_some_and(|item| {
                                item["workspaceId"] == fact["payload"]["workspaceId"]
                            }))
                    {
                        return Err(error("IDEMPOTENCY_KEY_REUSED"));
                    }
                }
                Ok((vec![], Value::Null))
            })
            .map(drop)
    }

    pub(crate) async fn github_repo_import(
        &self,
        payload: &Value,
        cli: &GithubCli,
    ) -> Result<Value> {
        import_deadline(payload)?;
        let project_id = &payload["projectId"];
        let project = self.github_project(project_id)?;
        let name = text(payload, "repository")?;
        let (_, short_name) = repository_name(name)?;
        let account_id =
            positive_id(&payload["accountId"]).ok_or_else(|| error("GITHUB_REQUEST_INVALID"))?;
        let repo_id =
            positive_id(&payload["repositoryId"]).ok_or_else(|| error("GITHUB_REQUEST_INVALID"))?;
        let parent = Path::new(text(payload, "parentDirectory")?);
        if !parent.is_absolute() {
            return Err(error("GITHUB_DESTINATION_UNAVAILABLE"));
        }
        let parent = tokio::fs::canonicalize(parent)
            .await
            .map_err(|_| error("GITHUB_DESTINATION_UNAVAILABLE"))?;
        if !parent.is_dir()
            || parent
                .components()
                .any(|part| part.as_os_str().eq_ignore_ascii_case(".git"))
        {
            return Err(error("GITHUB_DESTINATION_UNAVAILABLE"));
        }
        let directory = parent.join(short_name);
        let working = directory
            .to_str()
            .filter(|path| path.len() <= 4096)
            .ok_or_else(|| error("GITHUB_DESTINATION_UNAVAILABLE"))?;
        let snapshot = self.store.runtime_projections()?;
        let registered = array(&snapshot["workspaces"], "items")
            .iter()
            .find(|w| w["workingDirectory"] == working);
        self.check_github_command_scope(payload, working, registered)?;
        let linked =
            registered.is_some_and(|w| array(&project, "workspaceIds").contains(&w["workspaceId"]));
        if !linked && project["revision"] != payload["expectedProjectRevision"] {
            return Err(error("STALE_PROJECT_REVISION"));
        }
        if let Some(w) = registered {
            if self
                .store
                .workspace_project(text(w, "workspaceId")?)?
                .is_some_and(|owner| *project_id != owner)
            {
                return Err(error("WORKSPACE_ALREADY_LINKED"));
            }
        }
        if cli.account().await?["id"] != account_id {
            return Err(error("GITHUB_ACCOUNT_CHANGED"));
        }
        let verified = cli
            .api(&format!("repos/{name}"), "GITHUB_REPOSITORY_UNAVAILABLE")
            .await?;
        let record = repository(&verified).ok_or_else(|| error("GITHUB_RESPONSE_INVALID"))?;
        if record["id"] != repo_id || !text(&record, "name")?.eq_ignore_ascii_case(name) {
            return Err(error("GITHUB_REPOSITORY_UNAVAILABLE"));
        }
        cli.checkout(&parent, &directory, text(&record, "name")?)
            .await?;
        if cli.account().await?["id"] != account_id {
            return Err(error("GITHUB_ACCOUNT_CHANGED"));
        }
        let canonical = providers::validate_workspace_for_registration(working)
            .await
            .map_err(Error)?;
        self.link_github_checkout(payload, &canonical, &record)
            .await
    }

    async fn link_github_checkout(
        &self,
        payload: &Value,
        working: &str,
        repo: &Value,
    ) -> Result<Value> {
        let _guard = self.operations.lock().await;
        if self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(error("HOST_CLOSING"));
        }
        import_deadline(payload)?;
        let project = self.github_project(&payload["projectId"])?;
        let snapshot = self.store.runtime_projections()?;
        let previous = array(&snapshot["workspaces"], "items")
            .iter()
            .find(|w| w["workingDirectory"] == working);
        let result = |workspace: &Value| {
            json!({"outcome":"applied","reasonCode":"GITHUB_REPOSITORY_LINKED",
            "projectId":payload["projectId"],"commandId":payload["commandId"],"repositoryId":repo["id"],"workspaceId":workspace})
        };
        if let Some(w) =
            previous.filter(|w| array(&project, "workspaceIds").contains(&w["workspaceId"]))
        {
            return Ok(result(&w["workspaceId"]));
        }
        if project["revision"] != payload["expectedProjectRevision"] {
            return Err(error("GITHUB_IMPORT_PROJECT_CHANGED"));
        }
        let display: String = text(repo, "name")?.chars().take(80).collect();
        let registered = self.workspace_action("workspace_register", &json!({"commandId":payload["commandId"],"createdAt":payload["createdAt"],"expiresAt":payload["expiresAt"],
            "workingDirectory":working,"displayName":display})).await?;
        if registered["outcome"] != "applied"
            && registered["reasonCode"] != "WORKSPACE_ALREADY_REGISTERED"
        {
            return Err(error(text(&registered, "reasonCode")?));
        }
        let receipt = self.store.transaction(|events| crate::project_memory::apply(events, "project_link_workspace", &json!({"commandId":payload["commandId"],
            "createdAt":payload["createdAt"],"expiresAt":payload["expiresAt"],"projectId":payload["projectId"],
            "expectedProjectRevision":payload["expectedProjectRevision"],"workspaceId":registered["workspaceId"]})))?;
        if receipt["outcome"] != "applied" {
            return Err(error(text(&receipt, "reasonCode")?));
        }
        Ok(result(&registered["workspaceId"]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_names_are_single_safe_owner_and_checkout_components() {
        for value in [
            "-owner/repo",
            "owner/../repo",
            "owner/..",
            "owner/.git",
            "owner/repo.",
            "owner/%2f",
            "owner/r\\e",
            "https://github.com/owner/repo",
        ] {
            assert!(repository_name(value).is_err(), "{value}");
        }
        assert_eq!(
            repository_name("Test-Owner/Project_x.y").unwrap(),
            ("Test-Owner", "Project_x.y")
        );
    }

    #[cfg(unix)]
    mod unix {
        use super::*;
        use std::{fs, os::unix::fs::PermissionsExt};

        fn write_program(path: &Path, script: &str) {
            fs::write(path, script).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }

        struct Fixture {
            _test: tempfile::TempDir,
            host: std::sync::Arc<Host>,
            cli: GithubCli,
            parent: PathBuf,
            project: Value,
            other: Value,
        }

        fn request(mut payload: Value) -> Value {
            let time = chrono::Utc::now();
            payload["commandId"] = json!(format!("cmd:{}", uuid::Uuid::new_v4()));
            payload["createdAt"] = json!(time.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
            payload["expiresAt"] = json!((time + chrono::Duration::minutes(5))
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
            payload
        }

        impl Fixture {
            async fn new() -> Self {
                let test = tempfile::tempdir().unwrap();
                let host = Host::open(test.path().join("data")).unwrap();
                let cli = GithubCli {
                    gh: test.path().join("gh-fixture"),
                    git: test.path().join("git-fixture"),
                };
                write_program(
                    &cli.gh,
                    r#"#!/bin/sh
set -eu
case "$7" in
  user) echo '{"id":701,"login":"test-owner","access_token":"CANARY"}' ;;
  user/repos\?*) echo '[{"id":123,"full_name":"test-owner/private-source","private":true,"clone_url":"CANARY","description":"CANARY"}]' ;;
  repos/test-owner/private-source) echo '{"id":123,"full_name":"test-owner/private-source","private":true,"clone_url":"CANARY"}' ;;
  *) exit 4 ;;
esac
"#,
                );
                write_program(
                    &cli.git,
                    r#"#!/bin/sh
set -eu
mode=
for arg in "$@"; do
  if [ "$arg" = clone ]; then mode=clone; fi
  previous="${last-}"
  last="$arg"
done
if [ "$mode" = clone ]; then
  if [ -f "$PWD/slow-clone" ]; then touch "$PWD/clone-started"; sleep 0.35; fi
  case "$previous" in https://github.com/test-owner/private-source.git) ;; *) exit 5;; esac
  git -C "$last" init --quiet --template=
  git -C "$last" remote add origin "$previous"
  printf 'Local fixture for a private repository\n' > "$last/README.md"
else
  exec git "$@"
fi
"#,
                );
                let parent = test.path().join("project folders");
                fs::create_dir(&parent).unwrap();
                let project = host
                    .action("project_create", request(json!({"name":"Reports"})))
                    .await
                    .unwrap()["projectId"]
                    .clone();
                let other = host
                    .action("project_create", request(json!({"name":"Other"})))
                    .await
                    .unwrap()["projectId"]
                    .clone();
                Self {
                    _test: test,
                    host,
                    cli,
                    parent,
                    project,
                    other,
                }
            }
            fn payload(&self, project: &Value) -> Value {
                request(
                    json!({"projectId":project,"expectedProjectRevision":self.host.github_project(project).unwrap()["revision"],
                    "accountId":701,"repositoryId":123,"repository":"test-owner/private-source","parentDirectory":self.parent}),
                )
            }
        }

        #[tokio::test]
        async fn private_list_clone_link_and_retry_preserve_scope() {
            let f = Fixture::new().await;
            let listed = f
                .host
                .github_repositories_read(&json!({"projectId":f.project,"page":1}), &f.cli)
                .await
                .unwrap();
            assert_eq!(listed["account"]["login"], "test-owner");
            assert_eq!(
                listed["repositories"],
                json!([{"id":123,"name":"test-owner/private-source","private":true}])
            );
            assert!(!listed.to_string().contains("CANARY"));
            let mut payload = f.payload(&f.project);
            payload["accountId"] = 702.into();
            assert_eq!(
                f.host
                    .github_repo_import(&payload, &f.cli)
                    .await
                    .unwrap_err()
                    .0,
                "GITHUB_ACCOUNT_CHANGED"
            );
            assert!(!f.parent.join("private-source").exists());
            payload["accountId"] = 701.into();
            payload["repositoryId"] = 124.into();
            assert_eq!(
                f.host
                    .github_repo_import(&payload, &f.cli)
                    .await
                    .unwrap_err()
                    .0,
                "GITHUB_REPOSITORY_UNAVAILABLE"
            );
            payload["repositoryId"] = 123.into();
            let out = f.host.github_repo_import(&payload, &f.cli).await.unwrap();
            assert_eq!(out["reasonCode"], "GITHUB_REPOSITORY_LINKED");
            assert_eq!(
                f.host.github_repo_import(&payload, &f.cli).await.unwrap(),
                out
            );
            assert_eq!(
                f.host.github_project(&f.project).unwrap()["workspaceIds"],
                json!([out["workspaceId"]])
            );
            assert_eq!(
                f.host.github_project(&f.other).unwrap()["workspaceIds"],
                json!([])
            );
            assert!(f.parent.join("private-source/README.md").is_file());
            let wrong_project = f.payload(&f.other);
            assert_eq!(
                f.host
                    .github_repo_import(&wrong_project, &f.cli)
                    .await
                    .unwrap_err()
                    .0,
                "WORKSPACE_ALREADY_LINKED"
            );
            let other_parent = f.parent.join("other");
            fs::create_dir(&other_parent).unwrap();
            payload["parentDirectory"] = json!(other_parent);
            assert_eq!(
                f.host
                    .github_repo_import(&payload, &f.cli)
                    .await
                    .unwrap_err()
                    .0,
                "IDEMPOTENCY_KEY_REUSED"
            );
            assert!(!other_parent.join("private-source").exists());
            assert!(!f
                .host
                .store
                .read_events()
                .unwrap()
                .iter()
                .any(|event| event.to_string().contains("CANARY")));
            f.host.shutdown().await;
        }

        #[tokio::test]
        async fn occupied_destination_is_preserved_and_scope_change_leaves_a_reusable_checkout() {
            let f = Fixture::new().await;
            let destination = f.parent.join("private-source");
            fs::create_dir(&destination).unwrap();
            fs::write(destination.join("owner.txt"), b"owner file").unwrap();
            let payload = f.payload(&f.project);
            assert_eq!(
                f.host
                    .github_repo_import(&payload, &f.cli)
                    .await
                    .unwrap_err()
                    .0,
                "GITHUB_DESTINATION_OCCUPIED"
            );
            assert_eq!(
                fs::read(destination.join("owner.txt")).unwrap(),
                b"owner file"
            );
            fs::rename(&destination, f.parent.join("owner-folder")).unwrap();
            fs::write(f.parent.join("slow-clone"), []).unwrap();
            let change_scope = async {
                tokio::time::timeout(Duration::from_secs(5), async {
                    while !f.parent.join("clone-started").exists() {
                        tokio::time::sleep(Duration::from_millis(10)).await;
                    }
                })
                .await
                .unwrap();
                let change = f.host.action("project_message", request(json!({"projectId":f.project,
                    "expectedProjectRevision":payload["expectedProjectRevision"],"title":"New context","text":"The owner added context."}))).await.unwrap();
                assert_eq!(change["outcome"], "applied");
            };
            let (changed, ()) =
                tokio::join!(f.host.github_repo_import(&payload, &f.cli), change_scope);
            assert_eq!(changed.unwrap_err().0, "GITHUB_IMPORT_PROJECT_CHANGED");
            assert_eq!(
                f.host.github_project(&f.project).unwrap()["workspaceIds"],
                json!([])
            );
            assert!(destination.join(".git").is_dir());
            let retry = f
                .host
                .github_repo_import(&f.payload(&f.project), &f.cli)
                .await
                .unwrap();
            assert_eq!(retry["outcome"], "applied");
            f.host.shutdown().await;
        }
    }
}
