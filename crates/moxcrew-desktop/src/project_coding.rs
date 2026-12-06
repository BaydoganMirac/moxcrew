use super::*;

#[derive(Default)]
pub(super) struct CodingView {
    project: String,
    workspace: String,
    file: usize,
    show_tasks: bool,
    compose: bool,
    drafts: HashMap<String, WorkDraft>,
    team_drafts: HashMap<String, TeamDraft>,
    show_crews: bool,
}

impl CodingView {
    pub(super) fn select_for(&mut self, project: &str, workspace: &str) {
        if self.project != project {
            self.project = project.into();
            self.compose = false;
        }
        self.select(workspace);
    }

    pub(super) fn select(&mut self, workspace: &str) {
        if self.workspace != workspace {
            self.workspace = workspace.into();
            self.file = 0;
        }
    }
}

impl Console {
    pub(super) fn map_code(
        &mut self,
        ui: &mut Ui,
        snapshot: &Value,
        data: &MapData<'_>,
        commands: &mut Vec<Command>,
    ) {
        let project = text(data.project, "projectId");
        if self.project_map.coding.project != project {
            self.project_map.coding.select_for(project, "");
        }
        if data.worktrees.is_empty() {
            hint(
                ui,
                "Link a Git worktree to queue coding tasks and review changes.",
            );
            if control(ui, "Choose from GitHub", studio::commands_ready(ui)).clicked() {
                self.open_github_import(project);
            }
            if control(ui, "Manage project folders", true).clicked() {
                self.project_map.close();
                self.tab = Tab::Projects;
                self.quick_start.open = false;
            }
            return;
        }
        if !data
            .worktrees
            .iter()
            .any(|w| w["workspaceId"] == self.project_map.coding.workspace)
        {
            self.project_map
                .coding
                .select(text(data.worktrees[0], "workspaceId"));
        }
        let mut selected = self.project_map.coding.workspace.clone();
        ui.horizontal_wrapped(|ui| {
            choose_refs(
                ui,
                "map-code-worktree",
                "Git worktree",
                &mut selected,
                &data.worktrees,
                ("workspaceId", "displayName"),
                false,
            );
            if view_control(ui, "New coding task", true, true).clicked() {
                self.project_map.coding.compose = !self.project_map.coding.compose;
            }
        });
        self.project_map.coding.select(&selected);
        let Some(worktree) = data
            .worktrees
            .iter()
            .find(|worktree| worktree["workspaceId"] == selected)
        else {
            return;
        };
        if self.project_map.coding.compose {
            card(ui, |ui| {
                let draft = self
                    .project_map
                    .coding
                    .drafts
                    .entry(project.to_owned())
                    .or_default();
                draft.workspace.clone_from(&selected);
                field(ui, "Task name", &mut draft.title, 160, false);
                multiline(ui, "Instruction", &mut draft.instruction, 50_000, 3);
                hint(
                    ui,
                    "Review the queued task before starting. Instructions stay local.",
                );
                if submit(ui, "Add to queue", "work_enqueue") {
                    match draft.payload(snapshot) {
                        Ok(mut payload) => {
                            payload["expectedProjectId"] = json!(project);
                            commands.push(Command::new("work_enqueue", payload));
                            self.project_map.coding.show_tasks = true;
                            self.project_map.coding.compose = false;
                            self.form_error = None;
                        }
                        Err(error) => self.form_error = Some(error),
                    }
                }
                if let Some(error) = self.form_error {
                    ui.colored_label(colors(ui).danger, t(ui, error));
                }
            });
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            for (tasks, label) in [(false, "Changes"), (true, "Task runs")] {
                if studio::compact_button(
                    ui,
                    t(ui, label).as_ref(),
                    if self.project_map.coding.show_tasks == tasks {
                        studio::ButtonKind::Primary
                    } else {
                        studio::ButtonKind::Ghost
                    },
                    true,
                )
                .clicked()
                {
                    self.project_map.coding.show_tasks = tasks;
                }
            }
        });
        ui.add_space(8.0);
        if self.project_map.coding.show_tasks {
            if coding_scope(snapshot, project).is_none() {
                hint(ui, "Loading project work…");
                return;
            }
            let tasks: Vec<_> = data
                .work
                .iter()
                .copied()
                .filter(|item| item["workingDirectory"] == worktree["workingDirectory"])
                .collect();
            self.coding_runs(ui, snapshot, project, &tasks, commands);
        } else {
            self.coding_diff(ui, snapshot, project, &selected, commands);
        }
    }

    fn coding_runs(
        &mut self,
        ui: &mut Ui,
        snapshot: &Value,
        project: &str,
        tasks: &[&Value],
        commands: &mut Vec<Command>,
    ) {
        if tasks.is_empty() {
            hint(ui, "No coding tasks in this worktree yet.");
        }
        if !codex_ready(snapshot) {
            hint(ui, "Codex not ready");
            if control(ui, "Open providers", true).clicked() {
                self.project_map.close();
                self.tab = Tab::Providers;
            }
        }
        for item in tasks.iter().rev() {
            ui.push_id(text(item, "workItemId"), |ui| {
                studio::ledger_row(ui, state_accent(ui, text(item, "status")), false, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(text(item, "title"));
                        status(ui, text(item, "status"));
                    });
                    ui.collapsing(t(ui, "Instruction"), |ui| {
                        ui.add(
                            egui::Label::new(text(item, "instruction"))
                                .wrap()
                                .selectable(true),
                        );
                    });
                    let run = array(&snapshot["work"]["runs"])
                        .iter()
                        .rev()
                        .find(|run| run["workItemId"] == item["workItemId"]);
                    if let Some(run) = run {
                        ui.horizontal_wrapped(|ui| {
                            status(ui, text(run, "status"));
                            raw_hint(ui, &format_time(ui, text(run, "startedAt")));
                            if !text(run, "terminalAt").is_empty() {
                                raw_hint(ui, &format_time(ui, text(run, "terminalAt")));
                            }
                        });
                    }
                    self.work_controls(ui, snapshot, commands, item, run, Some(project));
                });
            });
        }
    }

    fn coding_diff(
        &mut self,
        ui: &mut Ui,
        snapshot: &Value,
        project: &str,
        workspace: &str,
        commands: &mut Vec<Command>,
    ) {
        let receipt = &snapshot["projectGit"];
        let changes = &receipt["changes"];
        let matches = receipt["projectId"] == project && receipt["workspaceId"] == workspace;
        let ready = studio::commands_ready(ui) && commands.is_empty();
        ui.horizontal_wrapped(|ui| {
            if matches && receipt["reasonCode"] == "PROJECT_GIT_READ" {
                let branch = text(changes, "branch");
                ui.strong(if branch.is_empty() {
                    t(ui, "Detached HEAD")
                } else {
                    branch.into()
                });
            }
            let read = control(ui, "Read Git changes", ready).clicked();
            #[cfg(feature = "ui-smoke")]
            let read = read || (ready && std::mem::take(&mut self.project_map.smoke_read));
            if read {
                self.project_map.coding.file = 0;
                commands.push(Command::new(
                    "project_git_read",
                    json!({"projectId":project,"workspaceId":workspace}),
                ));
            }
        });
        hint(ui, "Changes are a worktree snapshot. They may include your edits and changes from other runs.");
        if !matches || receipt["reasonCode"] != "PROJECT_GIT_READ" {
            if matches {
                ui.colored_label(colors(ui).danger, t(ui, text(receipt, "reasonCode")));
            }
            return;
        }
        if changes["stagedOnly"] == true {
            hint(
                ui,
                "This worktree has no first commit. The patch shows staged changes.",
            );
        }
        if changes["truncated"] == true {
            hint(ui, "This preview reached its size limit.");
        }
        let patches = git_patches(text(changes, "patch"));
        let untracked = array(&changes["untracked"]);
        if patches.is_empty() && untracked.is_empty() {
            hint(ui, "No changes to review.");
            return;
        }
        ui.add_space(8.0);
        let code_ink = Color32::from_rgb(220, 233, 250);
        egui::Frame::new()
            .fill(Color32::from_rgb(24, 36, 55))
            .corner_radius(10)
            .inner_margin(12)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.visuals_mut().override_text_color = Some(code_ink);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::from_rgb(38, 53, 78);
                ui.visuals_mut().widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 66, 92);
                ui.visuals_mut().widgets.active.weak_bg_fill = Color32::from_rgb(48, 66, 92);
                if !patches.is_empty() {
                    self.project_map.coding.file =
                        self.project_map.coding.file.min(patches.len() - 1);
                    egui::ComboBox::from_id_salt("map-patch-file")
                        .selected_text(patches[self.project_map.coding.file].0)
                        .truncate()
                        .width(ui.available_width().min(440.0))
                        .show_ui(ui, |ui| {
                            for (index, (name, _)) in patches.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.project_map.coding.file,
                                    index,
                                    *name,
                                );
                            }
                        });
                    let (name, patch) = patches[self.project_map.coding.file];
                    egui::ScrollArea::both()
                        .id_salt(("map-patch-preview", workspace, name))
                        .max_height(410.0)
                        .show(ui, |ui| {
                            let mut job = egui::text::LayoutJob::default();
                            for line in patch.split_inclusive('\n') {
                                let mut format = egui::TextFormat::simple(
                                    egui::FontId::monospace(13.0),
                                    code_ink,
                                );
                                if line.starts_with('+') {
                                    format.background = Color32::from_rgb(25, 62, 53);
                                } else if line.starts_with('-') {
                                    format.background = Color32::from_rgb(79, 41, 54);
                                } else if line.starts_with("@@") {
                                    format.color = Color32::from_rgb(159, 193, 252);
                                }
                                job.append(line, 0.0, format);
                            }
                            ui.add(
                                egui::Label::new(job)
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .selectable(true),
                            );
                        });
                }
                if !untracked.is_empty() {
                    ui.collapsing(t(ui, "Untracked files (names only)"), |ui| {
                        for path in untracked.iter().filter_map(Value::as_str) {
                            ui.add(
                                egui::Label::new(RichText::new(path).monospace())
                                    .wrap()
                                    .selectable(true),
                            );
                        }
                    });
                }
            });
    }

    pub(super) fn map_teams(
        &mut self,
        ui: &mut Ui,
        snapshot: &Value,
        data: &MapData<'_>,
        commands: &mut Vec<Command>,
    ) {
        let project = text(data.project, "projectId");
        let teams = &data.teams;
        if coding_scope(snapshot, project).is_none() {
            hint(ui, "Loading project work…");
            return;
        }
        if data.worktrees.is_empty() && teams.is_empty() {
            ui.add_enabled_ui(!self.command_busy, |ui| {
                self.crew_hub_view(ui, snapshot, commands)
            });
            return;
        }
        ui.horizontal(|ui| {
            for (show_crews, name) in [(false, "Coding teams"), (true, "Project crews")] {
                if studio::compact_button(
                    ui,
                    t(ui, name).as_ref(),
                    if self.project_map.coding.show_crews == show_crews {
                        studio::ButtonKind::Primary
                    } else {
                        studio::ButtonKind::Ghost
                    },
                    true,
                )
                .clicked()
                {
                    self.project_map.coding.show_crews = show_crews;
                }
            }
        });
        ui.add_space(12.0);
        if self.project_map.coding.show_crews {
            ui.add_enabled_ui(!self.command_busy, |ui| {
                self.crew_hub_view(ui, snapshot, commands)
            });
            return;
        }
        let mut draft = self
            .project_map
            .coding
            .team_drafts
            .remove(project)
            .unwrap_or_default();
        std::mem::swap(&mut self.team, &mut draft);
        self.coding_team_form(
            ui,
            snapshot,
            commands,
            Some((project, &data.worktrees)),
            teams.is_empty(),
        );
        std::mem::swap(&mut self.team, &mut draft);
        self.project_map
            .coding
            .team_drafts
            .insert(project.to_owned(), draft);
        for team in teams.iter().rev() {
            let tasks = array(&team["tasks"]);
            ui.push_id(text(team, "teamId"), |ui| {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(studio::title(text(team, "name"), 22.0));
                        status(ui, text(team, "status"));
                    });
                    ui.add(egui::Label::new(text(team, "goal")).wrap());
                    ui.add_space(12.0);
                    if ui.available_width() >= 660.0 && !tasks.is_empty() {
                        ui.columns(tasks.len(), |columns| {
                            for (column, task) in columns.iter_mut().zip(tasks) {
                                coding_team_stage(column, team, task);
                            }
                        });
                    } else {
                        for task in tasks {
                            coding_team_stage(ui, team, task);
                        }
                    }
                    ui.add_space(12.0);
                    if data
                        .worktrees
                        .iter()
                        .any(|workspace| workspace["workspaceId"] == team["workspaceId"])
                        && control(ui, "Open code review", true).clicked()
                    {
                        self.project_map
                            .coding
                            .select_for(project, text(team, "workspaceId"));
                        self.project_map.coding.show_tasks = false;
                        self.project_map.show(MapView::Code);
                    }
                    self.coding_team_record(ui, snapshot, commands, team, Some(project));
                });
            });
            ui.add_space(12.0);
        }
    }
}

fn coding_team_stage(ui: &mut Ui, team: &Value, task: &Value) {
    let agent = array(&team["agents"])
        .iter()
        .find(|agent| agent["agentId"] == task["agentId"]);
    ui.push_id(text(task, "taskId"), |ui| {
        studio::ledger_row(ui, state_accent(ui, text(task, "status")), true, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(
                egui::Label::new(RichText::new(task_title(ui, task, team, agent)).strong()).wrap(),
            );
            status(ui, text(task, "status"));
            for dependency in array(&task["dependsOn"]) {
                if let Some(upstream) = array(&team["tasks"])
                    .iter()
                    .find(|upstream| upstream["taskId"] == *dependency)
                {
                    let upstream_agent = array(&team["agents"])
                        .iter()
                        .find(|agent| agent["agentId"] == upstream["agentId"]);
                    let title = task_title(ui, upstream, team, upstream_agent);
                    raw_hint(ui, &tf(ui, "Depends on {0}", &[title.as_ref()]));
                }
            }
            ui.collapsing(t(ui, "Task details"), |ui| {
                ui.add(
                    egui::Label::new(catalog_text(ui, task, "instruction"))
                        .wrap()
                        .selectable(true),
                );
                if let Some(agent) = agent {
                    ui.label(RichText::new(t(ui, "Expected handoff")).strong());
                    ui.add(
                        egui::Label::new(catalog_text(ui, &agent["pack"], "expectedOutput"))
                            .wrap()
                            .selectable(true),
                    );
                }
            });
        })
    });
}

fn git_patches(patch: &str) -> Vec<(&str, &str)> {
    let starts: Vec<_> = std::iter::once(0)
        .chain(
            patch
                .match_indices("\ndiff --git ")
                .map(|(offset, _)| offset + 1),
        )
        .chain(std::iter::once(patch.len()))
        .collect();
    starts
        .windows(2)
        .filter_map(|pair| {
            let section = &patch[pair[0]..pair[1]];
            let header = section.lines().next()?.strip_prefix("diff --git ")?;
            let file = section
                .lines()
                .find_map(|line| line.strip_prefix("+++ b/"))
                .or_else(|| section.lines().find_map(|line| line.strip_prefix("--- a/")))
                .unwrap_or(header)
                .trim_end_matches('\t');
            Some((file, section))
        })
        .collect()
}
