use super::output_studio::{
    artifact_key, artifact_preview, project_revision, studio_page, ArtifactKey,
};
use super::*;
use egui::{pos2, vec2, Rect, Vec2};

#[derive(Clone, Default, PartialEq, Eq)]
enum MapView {
    #[default]
    Overview,
    Resources,
    Plan,
    Outputs,
    Reader(ArtifactKey),
}

#[derive(Default)]
pub(in crate::ui) struct ProjectMap {
    open: bool,
    view: MapView,
    positions: HashMap<String, [Vec2; 3]>,
    catalog_request: Option<(Value, u64, u64)>,
    catalog_visible: bool,
    reader_requested: bool,
}

impl ProjectMap {
    pub(in crate::ui) fn is_open(&self) -> bool {
        self.open
    }

    pub(in crate::ui) fn close(&mut self) {
        self.open = false;
    }

    fn show(&mut self, view: MapView) {
        self.view = view;
        self.reader_requested = false;
    }
}

struct MapData<'a> {
    page: Option<&'a Value>,
    missions: Vec<&'a Value>,
    work: Vec<&'a Value>,
}

impl<'a> MapData<'a> {
    fn new(snapshot: &'a Value, project: &str) -> Self {
        let work_ids: HashSet<_> = jobs(snapshot)
            .iter()
            .filter(|job| text(job, "projectId") == project)
            .map(|job| text(job, "workItemId"))
            .filter(|id| !id.is_empty())
            .collect();
        Self {
            page: studio_page(snapshot, project),
            missions: array(&snapshot["projectCrews"]["missions"])
                .iter()
                .filter(|mission| text(mission, "projectId") == project)
                .collect(),
            work: items(&snapshot["work"])
                .iter()
                .filter(|work| work_ids.contains(text(work, "workItemId")))
                .collect(),
        }
    }

    fn resources(&self) -> &[Value] {
        self.page.map_or(&[], |page| array(&page["resources"]))
    }

    fn outputs(&self) -> &[Value] {
        self.page.map_or(&[], |page| array(&page["artifacts"]))
    }

    fn output(&self, key: &ArtifactKey) -> Option<&Value> {
        self.outputs()
            .iter()
            .find(|output| artifact_key(output) == *key)
    }
}

impl Console {
    #[cfg(feature = "ui-smoke")]
    pub(crate) fn project_map_smoke(&mut self, snapshot: &Value, reader: bool) {
        let project = text(&snapshot["projectMemory"]["projects"][0], "projectId");
        self.open_project_map(project);
        self.project_map.catalog_request = catalog_key(snapshot, project);
        if reader {
            let page = studio_page(snapshot, project).unwrap();
            self.open_map_artifact(&page["artifacts"][0]);
        }
    }

    pub(in crate::ui) fn open_project_map(&mut self, project: &str) {
        self.create.project = project.into();
        self.create.select_productive_view(0);
        self.tab = Tab::Create;
        self.project_map.open = true;
        self.project_map.show(MapView::Overview);
        self.project_map.catalog_request = None;
    }

    pub(in crate::ui) fn show_project_map(
        &mut self,
        root: &mut Ui,
        snapshot: &Value,
        commands: &mut Vec<Command>,
        notice: Option<&Notice>,
        can_retry: bool,
    ) {
        let projects = array(&snapshot["projectMemory"]["projects"]);
        let project = self.create.project.clone();
        let data = MapData::new(snapshot, &project);
        let view = self.project_map.view.clone();
        if data.page.is_none() && self.project_map.catalog_visible {
            self.project_map.catalog_request = None;
        }
        self.project_map.catalog_visible = data.page.is_some();
        if let Some(key) = catalog_key(snapshot, &project) {
            if self.project_map.catalog_request.as_ref() != Some(&key)
                && studio::commands_ready(root)
                && !self.hold_automatic_reads
            {
                self.project_map.catalog_request = Some(key);
                commands.push(Command::new(
                    "project_studio_read",
                    json!({"projectId":project}),
                ));
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(colors(root).canvas))
            .show(root, |ui| {
                let nav = navigation_palette(ui);
                egui::Frame::new()
                    .fill(nav.background)
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            let (mark, _) =
                                ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                            studio::mark(ui.painter(), mark);
                            ui.label(RichText::new("Moxcrew").color(nav.text).strong());
                            if control(ui, "Projects", true).clicked() {
                                self.project_map.close();
                                self.tab = Tab::Projects;
                            }
                            if view == MapView::Overview {
                                let mut selected = project.clone();
                                let name = projects
                                    .iter()
                                    .find(|item| text(item, "projectId") == project)
                                    .map(|item| std::borrow::Cow::Borrowed(text(item, "name")))
                                    .unwrap_or_else(|| t(ui, "Choose…"));
                                egui::ComboBox::from_id_salt("map-project-picker")
                                    .selected_text(name)
                                    .truncate()
                                    .width(190.0)
                                    .show_ui(ui, |ui| {
                                        for item in projects {
                                            ui.selectable_value(
                                                &mut selected,
                                                text(item, "projectId").to_owned(),
                                                text(item, "name"),
                                            );
                                        }
                                    });
                                if selected != project {
                                    self.open_project_map(&selected);
                                }
                                if control(ui, "Refresh", studio::commands_ready(ui)).clicked() {
                                    self.project_map.catalog_request = None;
                                }
                            } else if control(ui, "Back to map", true).clicked() {
                                self.project_map.show(MapView::Overview);
                            }
                            if control(ui, "Chat", true).clicked() {
                                self.project_map.close();
                            }
                        });
                    });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt(("project-map-scroll", &project, map_view_name(&view)))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::new().inner_margin(16).show(ui, |ui| {
                            if let Some(notice) = notice {
                                self.feedback(ui, notice, studio::commands_ready(ui), can_retry);
                                ui.add_space(8.0);
                            }
                            if !self.project_map.open || self.create.project != project {
                                return;
                            }
                            if project_revision(snapshot, &project).is_none() {
                                hint(ui, "Choose a project to open its map.");
                                return;
                            }
                            ui.label(studio::title(t(ui, map_view_name(&view)), 30.0));
                            ui.add_space(8.0);
                            match &view {
                                MapView::Overview => self.map_overview(ui, &project, &data),
                                MapView::Resources => {
                                    if let Some(page) =
                                        data.page.filter(|_| !data.resources().is_empty())
                                    {
                                        self.studio_resources(ui, snapshot, page, commands);
                                    } else {
                                        hint(ui, catalog_hint(&data, "No project resources yet."));
                                    }
                                }
                                MapView::Plan => self.map_plan(ui, &data),
                                MapView::Outputs => self.map_outputs(ui, &data),
                                MapView::Reader(key) => {
                                    self.map_reader(ui, snapshot, &data, key, commands)
                                }
                            }
                        });
                    });
            });
        if view != MapView::Overview && ui_escape(root) {
            self.project_map
                .show(if matches!(view, MapView::Reader(_)) {
                    MapView::Outputs
                } else {
                    MapView::Overview
                });
        }
    }

    fn map_overview(&mut self, ui: &mut Ui, project: &str, data: &MapData<'_>) {
        let slots = [MapView::Resources, MapView::Plan, MapView::Outputs];
        if ui.available_width() < 840.0 {
            for view in slots {
                self.map_section(ui, view, data, None);
                ui.add_space(8.0);
            }
        } else {
            let (board, _) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    (ui.available_height() - 58.0).clamp(340.0, 590.0),
                ),
                egui::Sense::hover(),
            );
            let positions = self
                .project_map
                .positions
                .entry(project.into())
                .or_default();
            let boxes = map_boxes(board, positions);
            let painter = ui.painter_at(board);
            let palette = colors(ui);
            let mut x = board.left() + 8.0;
            while x < board.right() {
                let mut y = board.top() + 8.0;
                while y < board.bottom() {
                    painter.circle_filled(pos2(x, y), 0.85, palette.border);
                    y += 16.0;
                }
                x += 16.0;
            }
            for pair in boxes.windows(2) {
                let start = pair[0].right_center();
                let end = pair[1].left_center();
                let mid = (start.x + end.x) * 0.5;
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    [start, pos2(mid, start.y), pos2(mid, end.y), end],
                    false,
                    Color32::TRANSPARENT,
                    egui::Stroke::new(1.5, palette.primary.gamma_multiply(0.62)),
                ));
                painter.circle_filled(start, 3.0, palette.primary);
                painter.circle_filled(end, 3.0, palette.primary);
            }
            for (index, (view, rect)) in slots.into_iter().zip(boxes).enumerate() {
                let mut node_ui =
                    ui.new_child(egui::UiBuilder::new().id_salt(index).max_rect(rect));
                node_ui.set_width(rect.width());
                let delta = self.map_section(&mut node_ui, view, data, Some(rect.height()));
                if delta != Vec2::ZERO {
                    let positions = self
                        .project_map
                        .positions
                        .entry(project.into())
                        .or_default();
                    positions[index] += delta;
                    positions[index] = map_boxes(board, positions)[index].min
                        - map_boxes(board, &[Vec2::ZERO; 3])[index].min;
                    ui.ctx().request_repaint();
                }
            }
            if self
                .project_map
                .positions
                .get(project)
                .is_some_and(|positions| *positions != [Vec2::ZERO; 3])
                && control(ui, "Reset layout", true).clicked()
            {
                self.project_map.positions.remove(project);
            }
        }
        ui.vertical_centered(|ui| {
            let palette = colors(ui);
            let new_work = ui
                .add(
                    egui::Button::new(
                        RichText::new(t(ui, "Give Mox a task"))
                            .color(palette.on_primary)
                            .strong(),
                    )
                    .fill(palette.primary)
                    .min_size(vec2(
                        ui.available_width().min(480.0),
                        studio::metrics::CONTROL_HEIGHT,
                    )),
                )
                .on_hover_text(t(ui, "Open chat · Ctrl / Cmd + K"));
            if new_work.clicked()
                || ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::K))
            {
                self.project_map.close();
                self.tab = Tab::Create;
                ui.memory_mut(|memory| {
                    memory.request_focus(egui::Id::new((
                        "chat-goal",
                        &self.create.project,
                        &self.create.ability,
                    )))
                });
            }
        });
    }

    fn map_section(
        &mut self,
        ui: &mut Ui,
        view: MapView,
        data: &MapData<'_>,
        height: Option<f32>,
    ) -> Vec2 {
        let palette = colors(ui);
        let fill = match view {
            MapView::Resources => palette.warning_surface,
            MapView::Plan => palette.info_surface,
            _ => palette.surface,
        };
        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, palette.control_border))
            .corner_radius(8)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                if let Some(height) = height {
                    ui.set_min_height(height - 22.0);
                }
                let mut delta = Vec2::ZERO;
                ui.horizontal_wrapped(|ui| {
                    ui.label(studio::title(t(ui, map_view_name(&view)), 16.0));
                    if height.is_some() {
                        let label = t(ui, "Move on map");
                        let response = ui.add(
                            egui::Button::new(label.as_ref()).sense(egui::Sense::click_and_drag()),
                        );
                        #[cfg(test)]
                        ui.data_mut(|data| {
                            data.insert_temp(
                                egui::Id::new(("map-handle", map_view_name(&view))),
                                response.rect,
                            )
                        });
                        delta = response.drag_delta();
                        if response.has_focus() {
                            delta += ui.input_mut(|input| {
                                let none = egui::Modifiers::NONE;
                                let right = input.consume_key(none, egui::Key::ArrowRight);
                                let left = input.consume_key(none, egui::Key::ArrowLeft);
                                let down = input.consume_key(none, egui::Key::ArrowDown);
                                let up = input.consume_key(none, egui::Key::ArrowUp);
                                vec2(
                                    (i32::from(right) - i32::from(left)) as f32,
                                    (i32::from(down) - i32::from(up)) as f32,
                                ) * 12.0
                            });
                        }
                        response.on_hover_text(t(ui, "Drag or use the arrow keys."));
                    }
                });
                match view {
                    MapView::Resources => map_names(
                        ui,
                        data.resources(),
                        catalog_hint(data, "No project resources yet."),
                    ),
                    MapView::Plan => {
                        if let Some(mission) = data.missions.last() {
                            ui.add(egui::Label::new(text(mission, "title")).truncate());
                            status(ui, text(mission, "status"));
                        } else if let Some(work) = data.work.last() {
                            ui.add(egui::Label::new(text(work, "title")).truncate());
                            status(ui, text(work, "status"));
                        } else {
                            hint(ui, "No project work yet.");
                        }
                    }
                    MapView::Outputs => map_names(
                        ui,
                        data.outputs(),
                        catalog_hint(data, "No project outputs yet."),
                    ),
                    _ => unreachable!(),
                }
                let action = match view {
                    MapView::Resources => "Open resources",
                    MapView::Plan => "Open work plan",
                    _ => "Open outputs",
                };
                if control(ui, action, true).clicked() {
                    if view == MapView::Outputs && data.outputs().len() == 1 {
                        self.open_map_artifact(&data.outputs()[0]);
                    } else {
                        self.project_map.show(view);
                    }
                }
                delta
            })
            .inner
    }

    fn map_plan(&mut self, ui: &mut Ui, data: &MapData<'_>) {
        if data.missions.is_empty() && data.work.is_empty() {
            hint(ui, "No project work yet.");
        }
        for mission in data.missions.iter().rev() {
            ui.push_id(text(mission, "missionId"), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(text(mission, "title")).strong());
                    status(ui, text(mission, "status"));
                });
                for task in array(&mission["tasks"]) {
                    ui.horizontal_wrapped(|ui| {
                        status(ui, text(task, "status"));
                        ui.label(text(task, "title"));
                    });
                }
            });
            ui.add_space(6.0);
        }
        if data.missions.is_empty() {
            for work in data.work.iter().rev() {
                ui.horizontal_wrapped(|ui| {
                    status(ui, text(work, "status"));
                    ui.label(text(work, "title"));
                });
            }
        }
        if control(ui, "Open project crews", true).clicked() {
            self.project_map.close();
            self.tab = Tab::Teams;
        }
    }

    fn map_outputs(&mut self, ui: &mut Ui, data: &MapData<'_>) {
        if data.outputs().is_empty() {
            hint(ui, catalog_hint(data, "No project outputs yet."));
        }
        for artifact in data.outputs() {
            let key = artifact_key(artifact);
            ui.push_id(&key, |ui| {
                if ui
                    .button(RichText::new(text(artifact, "name")).strong())
                    .clicked()
                {
                    self.open_map_artifact(artifact);
                }
                raw_hint(ui, text(artifact, "path"));
            });
        }
    }

    fn open_map_artifact(&mut self, artifact: &Value) {
        self.create.studio.reset_preview_position();
        self.project_map
            .show(MapView::Reader(artifact_key(artifact)));
    }

    fn map_reader(
        &mut self,
        ui: &mut Ui,
        snapshot: &Value,
        data: &MapData<'_>,
        key: &ArtifactKey,
        commands: &mut Vec<Command>,
    ) {
        let Some(artifact) = data.output(key) else {
            hint(
                ui,
                catalog_hint(data, "The selected output is no longer available."),
            );
            return;
        };
        let project = self.create.project.clone();
        let preview = artifact_preview(&self.create, snapshot, artifact);
        let ready = studio::commands_ready(ui);
        ui.horizontal_wrapped(|ui| {
            if control(ui, "Open outputs", true).clicked() {
                self.project_map.show(MapView::Outputs);
            }
            ui.label(RichText::new(text(artifact, "name")).strong());
            if control(ui, "Export copy", ready).clicked() {
                self.create.export_request = Some(CreateExportRequest {
                    project_id: project.clone(),
                    work_item_id: key.0.clone(),
                    path: key.1.clone(),
                    name: text(artifact, "name").into(),
                    expected_sha256: Some(key.2.clone()),
                });
            }
            if control(ui, "Revise in Chat", preview.is_some()).clicked() {
                self.use_visual_in_chat(artifact, String::new());
            }
        });
        ui.add_space(10.0);
        if !self.project_map.open {
            return;
        }
        if let Some(preview) = preview {
            chat::centered(ui, 840.0, |ui| {
                card(ui, |ui| {
                    self.studio_visual_preview(
                        ui,
                        snapshot,
                        artifact,
                        &preview["preview"],
                        commands,
                    )
                });
                if let Some(page) = data.page {
                    self.studio_artifact_review(ui, page, artifact, commands);
                }
            });
        } else {
            let retry = control(ui, "Preview", ready).clicked();
            if ready
                && commands.is_empty()
                && (retry || (!self.project_map.reader_requested && !self.hold_automatic_reads))
            {
                self.project_map.reader_requested = true;
                commands.push(Command::new("project_artifact_read", json!({"projectId":project,"workItemId":key.0,"path":key.1,"expectedSha256":key.2})));
            }
        }
    }
}

fn map_view_name(view: &MapView) -> &'static str {
    match view {
        MapView::Overview => "Project map",
        MapView::Resources => "Resources",
        MapView::Plan => "Work plan",
        MapView::Outputs => "Outputs",
        MapView::Reader(_) => "Output reader",
    }
}

fn catalog_key(snapshot: &Value, project: &str) -> Option<(Value, u64, u64)> {
    Some((
        snapshot["hostEpoch"].clone(),
        project_revision(snapshot, project)?,
        revision(&snapshot["work"]),
    ))
}

fn ui_escape(ui: &Ui) -> bool {
    ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

fn catalog_hint(data: &MapData<'_>, empty: &'static str) -> &'static str {
    if data.page.is_some() {
        empty
    } else {
        "Project files have not been loaded."
    }
}

fn map_names(ui: &mut Ui, values: &[Value], empty: &str) {
    if values.is_empty() {
        hint(ui, empty);
    }
    for value in values.iter().take(2) {
        ui.add(egui::Label::new(text(value, "name")).truncate());
    }
}

fn map_boxes(board: Rect, offsets: &[Vec2; 3]) -> [Rect; 3] {
    let w = board.width();
    let h = board.height();
    std::array::from_fn(|index| {
        let (left, top, width, height) = [
            (0.035, 0.34, 0.24, 126.0),
            (0.35, 0.43, 0.28, 154.0),
            (0.72, 0.16, 0.25, 142.0),
        ][index];
        let size = vec2(w * width, height);
        let offset = vec2(w * left, h * top) + offsets[index];
        let max = board.size() - size;
        let inside = offset.clamp(Vec2::ZERO, max);
        Rect::from_min_size(board.min + inside, size)
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{click, render, snapshot, state};
    use super::*;

    fn fixture() -> Value {
        let mut data = snapshot();
        data["projectStudio"] = json!({
            "reasonCode":"PROJECT_STUDIO_READ", "projectId":"project:one",
            "resources":[{"resourceId":"resource:one","name":"Notes.md"}],
            "artifacts":[{"workItemId":"work:one","path":"outputs/brief.md","sha256":"one","name":"Brief.md"}]
        });
        data["projectCrews"] = json!({"missions":[
            {"projectId":"project:two","title":"OTHER PROJECT"},
            {"projectId":"project:one","title":"Launch crew"}
        ]});
        data
    }

    #[test]
    fn projects_open_the_map_without_starting_work() {
        let mut data = fixture();
        data["projectMemory"]["projects"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
        let ctx = egui::Context::default();
        studio::install(&ctx);
        let mut console = Console::default();
        let commands = click(
            &ctx,
            &mut console,
            &data,
            false,
            "memory_control",
            "Open project map",
        );
        assert!(commands
            .iter()
            .all(|command| command.action == "project_studio_read"));
        assert!(console.project_map.is_open());
        assert_eq!(console.create.selected_project(), "project:one");
        let (_, labels) = render(&ctx, &mut console, &data, vec2(800.0, 560.0), false, vec![]);
        assert!(labels.iter().any(|label| label == "Notes.md"));
    }

    #[test]
    fn project_map_reads_only_the_selected_project_and_exact_output() {
        let data = fixture();
        let map = MapData::new(&data, "project:two");
        assert!(map.resources().is_empty() && map.outputs().is_empty() && map.work.is_empty());
        assert_eq!(map.missions.len(), 1);
        let map = MapData::new(&data, "project:one");
        assert_eq!(map.resources().len(), 1);
        assert_eq!(map.work.len(), 1);
        assert_eq!(text(map.missions[0], "title"), "Launch crew");
        let key = artifact_key(&map.outputs()[0]);
        assert!(map.output(&key).is_some());
        assert!(map.output(&(key.0, key.1, "another hash".into())).is_none());
    }

    #[test]
    fn project_map_reader_ignores_foreign_preview_and_requests_exact_version() {
        let mut data = fixture();
        let mut console = Console {
            create: state(),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        studio::install(&ctx);
        console.open_project_map("project:one");
        render(
            &ctx,
            &mut console,
            &data,
            vec2(1180.0, 812.0),
            false,
            vec![],
        );
        console.open_map_artifact(&data["projectStudio"]["artifacts"][0]);
        data["projectArtifact"] = json!({"reasonCode":"PROJECT_ARTIFACT_READ","projectId":"project:two","workItemId":"work:one","path":"outputs/brief.md","sha256":"one","preview":{"kind":"text","text":"FOREIGN PREVIEW"}});
        let (commands, labels) = render(
            &ctx,
            &mut console,
            &data,
            vec2(1180.0, 812.0),
            false,
            vec![],
        );
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].action, "project_artifact_read");
        assert_eq!(commands[0].payload["projectId"], "project:one");
        assert_eq!(commands[0].payload["expectedSha256"], "one");
        assert!(!labels.iter().any(|s| s.contains("FOREIGN PREVIEW")));
        data["projectArtifact"]["projectId"] = json!("project:one");
        data["projectArtifact"]["preview"]["text"] = json!("EXACT PREVIEW");
        let (commands, labels) =
            render(&ctx, &mut console, &data, vec2(800.0, 560.0), false, vec![]);
        assert!(commands.is_empty());
        assert!(labels.iter().any(|s| s.contains("EXACT PREVIEW")));
    }

    #[test]
    fn project_map_keeps_moved_sections_inside_the_canvas() {
        let board = Rect::from_min_size(pos2(12.0, 40.0), vec2(1040.0, 370.0));
        let positions = [vec2(-2000.0, 0.0), vec2(1500.0, -999.0), vec2(0.0, 999.0)];
        let boxes = map_boxes(board, &positions);
        assert!(boxes.iter().all(|node| board.contains_rect(*node)));
        assert_eq!(boxes[0].left(), board.left());
        assert_eq!(boxes[1].top(), board.top());
        assert_eq!(boxes[2].bottom(), board.bottom());
    }
}

#[cfg(test)]
mod drag_tests {
    use super::super::tests::{render, snapshot};
    use super::*;

    #[test]
    fn map_drag_moves_only_the_selected_project() {
        let data = snapshot();
        let ctx = egui::Context::default();
        studio::install(&ctx);
        let mut console = Console::default();
        console.open_project_map("project:one");
        let size = vec2(1180.0, 812.0);
        render(&ctx, &mut console, &data, size, false, vec![]);
        let handle = ctx
            .data(|data| data.get_temp::<Rect>(egui::Id::new(("map-handle", "Resources"))))
            .unwrap()
            .center();
        use egui::{Event, Modifiers, PointerButton};
        let pointer = |pos, pressed| Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        render(
            &ctx,
            &mut console,
            &data,
            size,
            false,
            vec![Event::PointerMoved(handle), pointer(handle, true)],
        );
        let end = handle + vec2(55.0, 29.0);
        render(
            &ctx,
            &mut console,
            &data,
            size,
            false,
            vec![Event::PointerMoved(end)],
        );
        render(
            &ctx,
            &mut console,
            &data,
            size,
            false,
            vec![pointer(end, false)],
        );
        let moved = console.project_map.positions["project:one"];
        assert!(moved[0].x > 0.0 && moved[0].y > 0.0);
        assert_eq!(moved[1..], [Vec2::ZERO; 2]);
        console.open_project_map("project:two");
        render(&ctx, &mut console, &data, size, false, vec![]);
        assert_eq!(
            console.project_map.positions["project:two"],
            [Vec2::ZERO; 3]
        );
        assert_eq!(console.project_map.positions["project:one"], moved);
    }
}
