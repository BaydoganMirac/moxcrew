use moxcrew_core::{now, Host};
use serde_json::{json, Value};

fn command(mut args: Value) -> Value {
    args["commandId"] = json!(format!("cmd:{}", uuid::Uuid::new_v4()));
    let created = chrono::Utc::now();
    args["createdAt"] = json!(created.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    args["expiresAt"] = json!((created + chrono::Duration::minutes(5))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    args
}
fn project(snapshot: &Value, id: &Value) -> Value {
    snapshot["projectMemory"]["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["projectId"] == *id)
        .unwrap()
        .clone()
}
async fn link(host: &Host, project_id: &Value, workspace_id: &Value, action: &str) {
    let p = project(&host.snapshot().unwrap(), project_id);
    let receipt = host.action(action, command(json!({"projectId":project_id,"workspaceId":workspace_id,"expectedProjectRevision":p["revision"]}))).await.unwrap();
    assert_eq!(receipt["outcome"], "applied");
}

#[tokio::test]
async fn owner_sources_keep_scope_across_relink_and_restart() {
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    let worktree = directory.path().join("repository");
    std::fs::create_dir_all(&worktree).unwrap();
    assert!(std::process::Command::new("git")
        .args(["init", "--quiet"])
        .arg(&worktree)
        .status()
        .unwrap()
        .success());
    let host = Host::open(data.clone()).unwrap();
    let workspace = host
        .action(
            "workspace_register",
            command(json!({"workingDirectory":worktree,"displayName":"Main worktree"})),
        )
        .await
        .unwrap()["workspaceId"]
        .clone();
    let a = host
        .action("project_create", command(json!({"name":"Billing"})))
        .await
        .unwrap()["projectId"]
        .clone();
    let b = host
        .action("project_create", command(json!({"name":"Other project"})))
        .await
        .unwrap()["projectId"]
        .clone();
    link(&host, &a, &workspace, "project_link_workspace").await;
    let p = project(&host.snapshot().unwrap(), &a);
    let message = command(
        json!({"projectId":a,"expectedProjectRevision":p["revision"],"title":"Money","text":"PRIVATE_MEMORY_CANARY · tutarlar kuruş olarak saklanır."}),
    );
    let receipt = host
        .action("project_message", message.clone())
        .await
        .unwrap();
    assert_eq!(
        host.action("project_message", message.clone())
            .await
            .unwrap(),
        receipt
    );
    let task = command(
        json!({"workspaceId":workspace,"title":"Amount schema","instruction":"PRIVATE_TASK_CANARY · integer minor units"}),
    );
    let queued = host.action("work_enqueue", task.clone()).await.unwrap();
    assert_eq!(host.action("work_enqueue", task).await.unwrap(), queued);
    let team_request = command(
        json!({"name":"Billing team","goal":"PRIVATE_TEAM_CANARY · check amount handling","workspaceId":workspace,"templateId":"release","orchestratorPackId":"pack:orchestrator","workerPackIds":["pack:release"],"settings":{"concurrency":1,"retryLimit":0,"timeoutMinutes":10,"failurePolicy":"stop"}}),
    );
    let team = host
        .action("team_create", team_request.clone())
        .await
        .unwrap();
    assert_eq!(
        host.action("team_create", team_request).await.unwrap(),
        team
    );
    link(&host, &a, &workspace, "project_unlink_workspace").await;
    link(&host, &b, &workspace, "project_link_workspace").await;
    let start = command(json!({"teamId":team["teamId"],"expectedTeamRevision":1}));
    host.action("team_start", start).await.unwrap();
    let snapshot = host.snapshot().unwrap();
    let t = snapshot["teams"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["teamId"] == team["teamId"])
        .unwrap();
    let question = &t["tasks"][0]["question"];
    assert!(question["questionId"].is_string());
    host.action("team_answer", command(json!({"teamId":team["teamId"],"questionId":question["questionId"],"answer":"PRIVATE_ANSWER_CANARY · local test target only","expectedTeamRevision":t["revision"]}))).await.unwrap();
    let current = host.snapshot().unwrap();
    let t = current["teams"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["teamId"] == team["teamId"])
        .unwrap();
    host.action("team_approve", command(json!({"teamId":team["teamId"],"taskId":t["tasks"][0]["taskId"],"decision":"approved","note":"PRIVATE_NOTE_CANARY · verify fixture only","expectedTeamRevision":t["revision"]}))).await.unwrap();
    let sources_a = host
        .action("project_memory_read", json!({"projectId":a}))
        .await
        .unwrap();
    let sources_b = host
        .action("project_memory_read", json!({"projectId":b}))
        .await
        .unwrap();
    assert_eq!(sources_a["total"], 5);
    assert_eq!(sources_b["total"], 0);
    let kinds = sources_a["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["kind"].as_str().unwrap())
        .collect::<Vec<_>>();
    for kind in [
        "message",
        "work_instruction",
        "team_goal",
        "owner_answer",
        "approval_note",
    ] {
        assert!(kinds.contains(&kind), "{kind}");
    }
    // Generated team work contains pack/task text but is not an owner source.
    assert!(
        host.snapshot().unwrap()["work"]["items"]
            .as_array()
            .unwrap()
            .len()
            > 1
    );
    let snapshot = host.snapshot().unwrap();
    assert!(snapshot["projectMemory"]["sources"].is_null());
    for version in [1, 2] {
        let mut cloud_input = snapshot.clone();
        cloud_input["sequence"] = json!(1);
        cloud_input["recordedAt"] = json!(now());
        cloud_input["agentPacks"] = cloud_input["packs"].clone();
        cloud_input["projectMemory"] = sources_a.clone();
        let outgoing =
            moxcrew_core::cloud::build_projection(&cloud_input, version, 1, "install:test")
                .unwrap()
                .to_string();
        assert!(!outgoing.contains("PRIVATE_"));
        assert!(!outgoing.contains(a.as_str().unwrap()));
        assert!(!outgoing.contains("projectMemory"));
    }
    let forged = command(
        json!({"projectId":b,"sourceId":receipt["sourceId"],"expectedSourceRevision":1,"title":"Forged","text":"Wrong project"}),
    );
    let forged_result = host.action("project_source_edit", forged).await;
    assert!(forged_result.is_err() || forged_result.unwrap()["outcome"] == "rejected");
    host.shutdown().await;
    drop(host);
    let restored = Host::open(data).unwrap();
    assert_eq!(
        restored
            .action("project_memory_read", json!({"projectId":a}))
            .await
            .unwrap(),
        sources_a
    );
    assert_eq!(
        restored.action("project_message", message).await.unwrap(),
        receipt
    );
    restored.shutdown().await;
}

fn append_unknown_start(data: &std::path::Path, work: &Value) {
    let store = moxcrew_core::store::Store::open(data.to_owned()).unwrap();
    let args = command(json!({}));
    let intent = json!({"schemaVersion":1,"intentId":args["commandId"],"idempotencyKey":args["commandId"],"type":"start_work","actorId":"local-owner","createdAt":args["createdAt"],"expiresAt":args["expiresAt"],"payload":{"workItemId":work,"expectedItemRevision":1}});
    let payload = json!({"intentId":args["commandId"],"workItemId":work,"expectedItemRevision":1,"ownerEpoch":uuid::Uuid::new_v4().to_string()});
    store
        .append(vec![
            moxcrew_core::event("command.requested", json!({"intent":intent})),
            moxcrew_core::event("run.launching", payload.clone()),
            moxcrew_core::event("run.start_unknown", payload),
        ])
        .unwrap();
}

#[tokio::test]
async fn task_retry_inherits_original_scope_including_no_project() {
    let directory = tempfile::tempdir().unwrap();
    let worktree = directory.path().join("repository");
    std::fs::create_dir_all(&worktree).unwrap();
    assert!(std::process::Command::new("git")
        .args(["init", "--quiet"])
        .arg(&worktree)
        .status()
        .unwrap()
        .success());
    let data = directory.path().join("data");
    let host = Host::open(data.clone()).unwrap();
    let w = host
        .action(
            "workspace_register",
            command(json!({"workingDirectory":worktree})),
        )
        .await
        .unwrap()["workspaceId"]
        .clone();
    let unbound = host
        .action(
            "work_enqueue",
            command(
                json!({"workspaceId":w,"title":"Old task","instruction":"Unbound owner source"}),
            ),
        )
        .await
        .unwrap()["workItemId"]
        .clone();
    let a = host
        .action(
            "project_create",
            command(json!({"name":"Original project"})),
        )
        .await
        .unwrap()["projectId"]
        .clone();
    let b = host
        .action("project_create", command(json!({"name":"New project"})))
        .await
        .unwrap()["projectId"]
        .clone();
    link(&host, &a, &w, "project_link_workspace").await;
    let bound = host.action("work_enqueue", command(json!({"workspaceId":w,"title":"Bound task","instruction":"Original project source"}))).await.unwrap()["workItemId"].clone();
    link(&host, &a, &w, "project_unlink_workspace").await;
    link(&host, &b, &w, "project_link_workspace").await;
    host.shutdown().await;
    drop(host);
    // Valid canonical failure prefixes, without starting any provider process.
    append_unknown_start(&data, &bound);
    append_unknown_start(&data, &unbound);
    let host = Host::open(data).unwrap();
    for id in [&bound, &unbound] {
        let snapshot = host.snapshot().unwrap();
        let item = snapshot["work"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["workItemId"] == *id)
            .unwrap();
        assert_eq!(item["status"], "blocked");
        let retry = command(json!({"workItemId":id,"expectedItemRevision":item["revision"]}));
        let receipt = host.action("work_retry", retry.clone()).await.unwrap();
        assert_eq!(receipt["outcome"], "applied");
        assert_eq!(host.action("work_retry", retry).await.unwrap(), receipt);
    }
    assert_eq!(
        host.action("project_memory_read", json!({"projectId":a}))
            .await
            .unwrap()["total"],
        2
    );
    assert_eq!(
        host.action("project_memory_read", json!({"projectId":b}))
            .await
            .unwrap()["total"],
        0
    );
    host.shutdown().await;
}

#[tokio::test]
async fn language_preferences_persist_without_changing_sources_or_cloud() {
    let directory = tempfile::tempdir().unwrap();
    let host = Host::open(directory.path().to_owned()).unwrap();
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"]["language"],
        "tr"
    );
    let project = host
        .action("project_create", command(json!({"name":"Yerel proje"})))
        .await
        .unwrap()["projectId"]
        .clone();
    host.action("project_message", command(json!({"projectId":project,"expectedProjectRevision":1,"title":"Kullanıcı kaynağı","text":"Do not translate this source · Türkçe kalır"}))).await.unwrap();
    let sources = host
        .action("project_memory_read", json!({"projectId":project}))
        .await
        .unwrap();
    let en = command(json!({"language":"en"}));
    let receipt = host.action("desktop_language", en.clone()).await.unwrap();
    assert_eq!(
        host.action("desktop_language", en.clone()).await.unwrap(),
        receipt
    );
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"]["language"],
        "en"
    );
    assert!(host
        .action("desktop_language", command(json!({"language":"xx"})))
        .await
        .is_err());
    assert_eq!(
        host.action("project_memory_read", json!({"projectId":project}))
            .await
            .unwrap(),
        sources
    );
    host.shutdown().await;
    drop(host);
    let host = Host::open(directory.path().to_owned()).unwrap();
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"]["language"],
        "en"
    );
    assert_eq!(host.action("desktop_language", en).await.unwrap(), receipt);
    let mut input = host.snapshot().unwrap();
    input["sequence"] = json!(1);
    input["recordedAt"] = json!(now());
    for version in [1, 2] {
        assert!(
            !moxcrew_core::cloud::build_projection(&input, version, 1, "install:test")
                .unwrap()
                .to_string()
                .contains("desktopPreferences")
        );
    }
    host.shutdown().await;
    drop(host);
    std::fs::write(
        directory.path().join("desktop-preferences.json"),
        "damaged preference",
    )
    .unwrap();
    let host = Host::open(directory.path().to_owned()).unwrap();
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"],
        json!({"language":"tr","reduceMotion":false,"error":true})
    );
    assert_eq!(
        std::fs::read_to_string(directory.path().join("desktop-preferences.json")).unwrap(),
        "damaged preference"
    );
    host.action("desktop_language", command(json!({"language":"tr"})))
        .await
        .unwrap();
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"]["error"],
        false
    );
    host.shutdown().await;
}

#[tokio::test]
async fn reduced_motion_persists_with_language_and_reads_legacy_preferences() {
    let temporary = tempfile::tempdir().unwrap();
    std::fs::write(
        temporary.path().join("desktop-preferences.json"),
        r#"{"schemaVersion":1,"language":"en"}"#,
    )
    .unwrap();
    let host = Host::open(temporary.path().to_owned()).unwrap();
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"],
        json!({"language":"en","reduceMotion":false,"error":false})
    );
    let request = command(json!({"reduceMotion":true}));
    let receipt = host
        .action("desktop_motion", request.clone())
        .await
        .unwrap();
    assert_eq!(receipt["reasonCode"], "DESKTOP_MOTION_SET");
    host.action("desktop_language", command(json!({"language":"tr"})))
        .await
        .unwrap();
    assert_eq!(
        host.action("desktop_motion", request.clone())
            .await
            .unwrap(),
        receipt
    );
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"],
        json!({"language":"tr","reduceMotion":true,"error":false})
    );
    assert!(host
        .action("desktop_motion", command(json!({"reduceMotion":"true"})))
        .await
        .is_err());
    host.shutdown().await;
    drop(host);
    let host = Host::open(temporary.path().to_owned()).unwrap();
    assert_eq!(
        host.snapshot().unwrap()["desktopPreferences"],
        json!({"language":"tr","reduceMotion":true,"error":false})
    );
    assert_eq!(
        host.action("desktop_motion", request).await.unwrap(),
        receipt
    );
    host.shutdown().await;
}

#[tokio::test]
async fn multilingual_source_limit_survives_host_intake_and_edit_without_truncation() {
    let directory = tempfile::tempdir().unwrap();
    let host = Host::open(directory.path().to_owned()).unwrap();
    let p = host
        .action("project_create", command(json!({"name":"Multilingual"})))
        .await
        .unwrap()["projectId"]
        .clone();
    let original = "記".repeat(50_000);
    let input = command(
        json!({"projectId":p,"title":"Source","text":original,"expectedProjectRevision":1}),
    );
    assert!(serde_json::to_vec(&input).unwrap().len() > 128 * 1024);
    let first = host.action("project_message", input).await.unwrap();
    assert_eq!(first["outcome"], "applied");
    assert_eq!(
        host.action("project_memory_read", json!({"projectId":p}))
            .await
            .unwrap()["sources"][0]["text"],
        original
    );
    let edited = "漢".repeat(50_000);
    let result = host.action("project_source_edit",command(json!({"projectId":p,"sourceId":first["sourceId"],"expectedSourceRevision":1,"title":"Edited","text":edited}))).await.unwrap();
    assert_eq!(result["outcome"], "applied");
    assert_eq!(
        host.action("project_memory_read", json!({"projectId":p}))
            .await
            .unwrap()["sources"][0]["text"],
        edited
    );
    let oversized = command(
        json!({"projectId":p,"expectedProjectRevision":3,"title":"Too large","text":"記".repeat(70_000)}),
    );
    assert_eq!(
        host.action("project_message", oversized)
            .await
            .unwrap_err()
            .0,
        "INVALID_PAYLOAD"
    );
    assert_eq!(Host::action_payload_limit("work_enqueue"), 128 * 1024);
    host.shutdown().await;
}

#[tokio::test]
async fn coding_workbench_preserves_scope_and_reads_real_changes_without_mutating_git() {
    use std::{fs, path::Path, process::Command};
    fn git(directory: &Path, args: &[&str]) {
        let output = Command::new("git")
            .current_dir(directory)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let directory = tempfile::tempdir().unwrap();
    let worktree = directory.path().join("worktree");
    fs::create_dir_all(&worktree).unwrap();
    git(&worktree, &["init", "-q", "-b", "main"]);
    fs::write(worktree.join("csv.ts"), "export const bom = '';\n").unwrap();
    fs::write(worktree.join("report.txt"), "before\n").unwrap();
    git(&worktree, &["add", "--", "csv.ts", "report.txt"]);
    let host = Host::open(directory.path().join("data")).unwrap();
    let workspace = host
        .action(
            "workspace_register",
            command(json!({"workingDirectory":worktree,"displayName":"Reports"})),
        )
        .await
        .unwrap()["workspaceId"]
        .clone();
    let owner = host
        .action("project_create", command(json!({"name":"Reports"})))
        .await
        .unwrap()["projectId"]
        .clone();
    let other = host
        .action("project_create", command(json!({"name":"Other"})))
        .await
        .unwrap()["projectId"]
        .clone();
    link(&host, &owner, &workspace, "project_link_workspace").await;
    let read = |id: &Value| json!({"projectId":id,"workspaceId":workspace});
    let unborn = host.action("project_git_read", read(&owner)).await.unwrap();
    assert_eq!(unborn["changes"]["stagedOnly"], true);
    assert!(unborn["changes"]["patch"]
        .as_str()
        .unwrap()
        .contains("new file mode"));
    git(
        &worktree,
        &[
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "user.name=Fixture",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "Initial",
        ],
    );
    fs::write(worktree.join("csv.ts"), "export const bom = '\\uFEFF';\n").unwrap();
    fs::write(worktree.join("report.txt"), "Şanlıurfa\n").unwrap();
    git(&worktree, &["add", "--", "csv.ts"]);
    fs::write(
        worktree.join("new test.txt"),
        "untracked private contents\n",
    )
    .unwrap();
    fs::write(
        worktree.join(".gitattributes"),
        "report.txt diff=fixture filter=fixture\n",
    )
    .unwrap();
    git(
        &worktree,
        &["config", "diff.fixture.command", "echo SHOULD_NOT_RUN"],
    );
    git(
        &worktree,
        &["config", "diff.fixture.textconv", "echo SHOULD_NOT_RUN"],
    );
    git(
        &worktree,
        &["config", "filter.fixture.clean", "echo SHOULD_NOT_RUN"],
    );
    git(&worktree, &["config", "filter.fixture.required", "true"]);
    let index = fs::read(worktree.join(".git/index")).unwrap();
    let before = host.snapshot().unwrap();
    let patch = host.action("project_git_read", read(&owner)).await.unwrap();
    let changes = &patch["changes"];
    assert_eq!(changes["branch"], "main");
    assert_eq!(changes["stagedOnly"], false);
    assert!(changes["patch"]
        .as_str()
        .unwrap()
        .contains("+export const bom = '\\uFEFF';"));
    assert!(changes["patch"].as_str().unwrap().contains("+Şanlıurfa"));
    assert!(changes["untracked"]
        .as_array()
        .unwrap()
        .contains(&json!("new test.txt")));
    assert!(!patch.to_string().contains("SHOULD_NOT_RUN"));
    assert!(!patch.to_string().contains("untracked private contents"));
    assert_eq!(fs::read(worktree.join(".git/index")).unwrap(), index);
    assert_eq!(host.snapshot().unwrap(), before);
    assert_eq!(
        host.action("project_git_read", read(&other))
            .await
            .unwrap_err()
            .0,
        "PROJECT_GIT_WORKTREE_UNAVAILABLE"
    );

    let enqueue = json!({"workspaceId":workspace,"expectedProjectId":owner,"title":"Fix CSV","instruction":"Check Turkish output"});
    let original = command(enqueue.clone());
    let queued = host.action("work_enqueue", original.clone()).await.unwrap();
    assert_eq!(queued["outcome"], "applied");
    let team = host.action("team_create", command(json!({"name":"Reports team","goal":"Verify CSV columns","workspaceId":workspace,"expectedProjectId":owner,"templateId":"product-feature","orchestratorPackId":"pack:orchestrator","workerPackIds":["pack:backend","pack:qa"],"settings":{"concurrency":1,"retryLimit":0,"timeoutMinutes":10,"failurePolicy":"stop"}}))).await.unwrap();
    let scope = host
        .action("project_coding_read", json!({"projectId":owner}))
        .await
        .unwrap();
    assert_eq!(scope["teamIds"], json!([team["teamId"]]));
    assert_eq!(scope["workItemIds"], json!([queued["workItemId"]]));
    let foreign = host
        .action("project_coding_read", json!({"projectId":other}))
        .await
        .unwrap();
    assert_eq!(foreign["teamIds"], json!([]));
    assert_eq!(foreign["workItemIds"], json!([]));
    let snapshot = host.snapshot().unwrap();
    assert_eq!(
        snapshot["teams"]["items"][0]["tasks"][1]["dependsOn"],
        json!([snapshot["teams"]["items"][0]["tasks"][0]["taskId"]])
    );
    let source = host
        .action("project_memory_read", json!({"projectId":owner}))
        .await
        .unwrap()["sources"][0]
        .clone();
    let proposal = host.action("project_decision_propose", command(json!({"projectId":owner,
        "expectedProjectRevision":project(&snapshot,&owner)["revision"],"title":"UTF-8 BOM","context":"CSV is opened in spreadsheets.","decision":"Write a UTF-8 BOM.","rationale":"Preserve Turkish characters.","consequences":"Keep the export test.","sources":[{"sourceId":source["sourceId"],"revision":source["revision"]}]}))).await.unwrap();
    assert_eq!(proposal["outcome"], "applied");
    let accepted = host.action("project_decision_accept", command(json!({"projectId":owner,"decisionId":proposal["decisionId"],"expectedDecisionRevision":1}))).await.unwrap();
    assert_eq!(accepted["outcome"], "applied");

    link(&host, &owner, &workspace, "project_unlink_workspace").await;
    link(&host, &other, &workspace, "project_link_workspace").await;
    assert_eq!(host.action("work_enqueue", original).await.unwrap(), queued);
    for (action, payload) in [
        ("work_enqueue", command(enqueue)),
        (
            "work_start",
            command(
                json!({"expectedProjectId":owner,"workItemId":queued["workItemId"],"expectedItemRevision":1}),
            ),
        ),
        (
            "team_start",
            command(
                json!({"expectedProjectId":other,"teamId":team["teamId"],"expectedTeamRevision":1}),
            ),
        ),
        ("project_git_read", read(&owner)),
    ] {
        assert_eq!(
            host.action(action, payload).await.unwrap_err().0,
            "PROJECT_GIT_WORKTREE_UNAVAILABLE",
            "{action}"
        );
    }
    host.shutdown().await;
}
