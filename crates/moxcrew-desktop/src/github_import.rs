use super::*;

#[derive(Default)]
pub(super) struct GithubImport {
    project: String,
    page: u64,
    page_command: String,
    import_command: String,
    repository: Value,
    pub(super) parent: String,
    filter: String,
}

impl Console {
    pub(super) fn open_github_import(&mut self, project: &str) {
        self.github_import = GithubImport {
            project: project.into(),
            page: 1,
            ..Default::default()
        };
    }

    #[cfg(feature = "ui-smoke")]
    pub(crate) fn github_import_smoke(&mut self, snapshot: &Value) {
        self.tab = Tab::Projects;
        let page = &snapshot["githubRepositories"];
        self.open_github_import(text(page, "projectId"));
        self.github_import.page_command = text(page, "commandId").into();
        self.github_import.repository = page["repositories"][0].clone();
        self.github_import.parent = "Projects".into();
    }

    fn github_page(&mut self, commands: &mut Vec<Command>, page: u64) {
        if !commands.is_empty() {
            return;
        }
        let command = Command::new(
            "github_repositories_read",
            json!({"projectId":self.github_import.project,"page":page}),
        );
        self.github_import.page = page;
        self.github_import.page_command = text(&command.payload, "commandId").to_owned();
        self.github_import.import_command.clear();
        self.github_import.repository = Value::Null;
        self.github_import.filter.clear();
        commands.push(command);
    }

    pub(super) fn github_import_dialog(
        &mut self,
        root: &Ui,
        snapshot: &Value,
        commands: &mut Vec<Command>,
    ) {
        let project_id = self.github_import.project.clone();
        if project_id.is_empty() {
            return;
        }
        let Some(project) = array(&snapshot["projectMemory"]["projects"])
            .iter()
            .find(|p| p["projectId"] == project_id)
        else {
            self.github_import = GithubImport::default();
            return;
        };
        let busy = !studio::commands_ready(root);
        let imported = &snapshot["githubRepoImport"];
        let import_reply = github_reply(imported, &project_id, &self.github_import.import_command);
        if import_reply
            && imported["outcome"] == "applied"
            && imported["reasonCode"] == "GITHUB_REPOSITORY_LINKED"
        {
            self.github_import = GithubImport::default();
            return;
        }
        if self.github_import.page_command.is_empty() && !busy {
            self.github_page(commands, 1);
        }
        let receipt = &snapshot["githubRepositories"];
        let scoped = github_reply(receipt, &project_id, &self.github_import.page_command);
        let current = scoped && receipt["reasonCode"] == "GITHUB_REPOSITORIES_READ";
        let mut close = false;
        let id = egui::Id::new(("github-repository-picker", &project_id));
        let margin = (root.ctx().content_rect().height() * 0.08).clamp(20.0, 64.0);
        let modal = egui::Modal::new(id).frame(studio::card(root))
            .area(egui::Modal::default_area(id).anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, margin)).fade_in(false))
            .show(root.ctx(), |ui| {
                ui.set_width((ui.ctx().viewport_rect().width() - 72.0).clamp(280.0, 550.0));
                ui.label(studio::title(t(ui, "Import a GitHub repository"), 24.0));
                raw_hint(ui, text(project, "name"));
                ui.add_space(10.0);
                ui.add_enabled_ui(!busy, |ui| {
                    if current {
                        ui.horizontal_wrapped(|ui| {
                            raw_hint(ui, &format!("@{}", text(&receipt["account"], "login")));
                            if control(ui, "Refresh account", true).clicked() { self.github_page(commands, 1); }
                        });
                        self.github_repositories(ui, receipt, commands);
                    } else if scoped {
                        ui.colored_label(colors(ui).danger, t(ui, text(receipt, "reasonCode")));
                        match text(receipt, "reasonCode") {
                            "GITHUB_CLI_NOT_FOUND" => {
                                hint(ui, "Install GitHub CLI and sign in to browse your repositories.");
                                ui.hyperlink_to(t(ui, "Get GitHub CLI"), "https://cli.github.com/");
                            }
                            "GITHUB_ACCOUNT_UNAVAILABLE" | "GITHUB_ACCOUNT_CHANGED" => {
                                hint(ui, "Use GitHub CLI to sign in or switch accounts, then refresh.");
                                ui.monospace("gh auth login --hostname github.com --web");
                            }
                            _ => {}
                        }
                        if control(ui, "Refresh account", true).clicked() { self.github_page(commands, 1); }
                    } else {
                        hint(ui, "Loading GitHub repositories…");
                    }
                    if import_reply {
                        let code = text(imported, "reasonCode");
                        ui.colored_label(colors(ui).danger, t(ui, code));
                        if code == "GITHUB_ACCOUNT_CHANGED" {
                            hint(ui, "Refresh the GitHub account and choose the repository again.");
                        }
                    }
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        close = control(ui, "Close", true).clicked();
                        let state = &self.github_import;
                        if current && !state.repository.is_null() && !state.parent.is_empty()
                            && submit(ui, "Clone and link", "github_repo_import") && commands.is_empty() {
                            let command = Command::new("github_repo_import", json!({"projectId":project_id,
                                "expectedProjectRevision":project["revision"],"accountId":receipt["account"]["id"],
                                "repositoryId":state.repository["id"],"repository":state.repository["name"],"parentDirectory":state.parent}));
                            self.github_import.import_command = text(&command.payload, "commandId").into();
                            commands.push(command);
                        }
                    });
                });
                if busy && !self.github_import.import_command.is_empty() && !import_reply {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {ui.spinner();hint(ui,"Cloning the repository and linking the worktree…");});
                }
            });
        if !busy && (close || modal.should_close()) {
            self.github_import = GithubImport::default();
        }
    }

    fn github_repositories(&mut self, ui: &mut Ui, receipt: &Value, commands: &mut Vec<Command>) {
        field(
            ui,
            "Filter this page",
            &mut self.github_import.filter,
            140,
            false,
        );
        let search = self.github_import.filter.trim().to_ascii_lowercase();
        let repos = array(&receipt["repositories"]);
        if !repos
            .iter()
            .any(|repo| text(repo, "name").to_ascii_lowercase().contains(&search))
        {
            hint(ui, "No matching GitHub repositories on this page.");
        }
        egui::ScrollArea::vertical()
            .id_salt("github-repository-list")
            .max_height((ui.ctx().viewport_rect().height() - 390.0).clamp(75.0, 272.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for repo in repos
                    .iter()
                    .filter(|repo| text(repo, "name").to_ascii_lowercase().contains(&search))
                {
                    let name = text(repo, "name");
                    ui.push_id(repo["id"].as_u64(), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .selectable_label(
                                    self.github_import.repository["id"] == repo["id"],
                                    name,
                                )
                                .clicked()
                            {
                                self.github_import.repository = repo.clone();
                                self.github_import.import_command.clear();
                            }
                            if repo["private"] == true {
                                status(ui, "Private repository");
                            }
                        });
                    });
                }
            });
        let page = self.github_import.page;
        if page > 1 || receipt["hasNext"] == true {
            ui.horizontal_wrapped(|ui| {
                if control(ui, "Previous page", page > 1).clicked() {
                    self.github_page(commands, page - 1);
                }
                if control(ui, "Next page", receipt["hasNext"] == true).clicked() {
                    self.github_page(commands, page + 1);
                }
            });
        }
        if !self.github_import.repository.is_null() {
            ui.add_space(10.0);
            let repo = text(&self.github_import.repository, "name");
            ui.strong(repo);
            if control(ui, "Choose where to clone", true).clicked() {
                self.folder_request = Some(folder::Target::GithubParent);
            }
            if !self.github_import.parent.is_empty() {
                let leaf = repo.rsplit('/').next().unwrap_or(repo);
                path_label(
                    ui,
                    &std::path::Path::new(&self.github_import.parent)
                        .join(leaf)
                        .to_string_lossy(),
                );
            }
        }
    }
}

fn github_reply(value: &Value, project: &str, command: &str) -> bool {
    !command.is_empty() && value["commandId"] == command && value["projectId"] == project
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Pos2, RawInput, Rect};

    fn frame(
        ctx: &egui::Context,
        console: &mut Console,
        data: &Value,
        events: Vec<Event>,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 560.0))),
                events,
                ..Default::default()
            },
            |ui| {
                commands.extend(console.show(ui, data, false, None, false));
            },
        )
        .drop_without_applying_deltas();
        commands
    }

    #[test]
    fn repository_picker_ignores_foreign_page_and_submits_only_selected_workspace() {
        let ctx = egui::Context::default();
        studio::install(&ctx);
        ctx.global_style_mut(|style| style.animation_time = 0.0);
        let mut console = Console {
            tab: Tab::Projects,
            ..Default::default()
        };
        let mut data = json!({"projectMemory":{"projects":[{"projectId":"project:one","name":"Reports","revision":4}]}});
        console.open_github_import("project:one");
        let first = frame(&ctx, &mut console, &data, Vec::new());
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].action, "github_repositories_read");
        let repo = json!({"id":6,"name":"fixture/private-repo","private":true});
        data["githubRepositories"] = json!({"projectId":"project:foreign","commandId":first[0].payload["commandId"],
            "reasonCode":"GITHUB_REPOSITORIES_READ","account":{"id":19,"login":"fixture"},"repositories":[repo]});
        console.github_import.repository = repo;
        console.github_import.parent = "/tmp/fixtureshelf".into();
        assert!(frame(&ctx, &mut console, &data, Vec::new()).is_empty());
        let button = egui::Id::new(("test-action", "github_repo_import", "Clone and link"));
        assert!(ctx.data(|d| d.get_temp::<Rect>(button)).is_none());
        data["githubRepositories"]["projectId"] = "project:one".into();
        frame(&ctx, &mut console, &data, Vec::new());
        let rect: Rect = ctx.data(|d| d.get_temp(button)).unwrap();
        assert!(
            rect.bottom() < 560.0,
            "button {rect:?}, viewport {:?}",
            ctx.content_rect()
        );
        let pos = rect.center();
        let mouse = |pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut console,
            &data,
            vec![Event::PointerMoved(pos), mouse(true)],
        );
        let actions = frame(&ctx, &mut console, &data, vec![mouse(false)]);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].action, "github_repo_import");
        let payload = &actions[0].payload;
        assert_eq!(payload["projectId"], "project:one");
        assert_eq!(payload["expectedProjectRevision"], 4);
        assert_eq!(payload["accountId"], 19);
        assert_eq!(payload["repositoryId"], 6);
        assert_eq!(payload["repository"], "fixture/private-repo");
        assert_eq!(payload["parentDirectory"], "/tmp/fixtureshelf");
    }
}
