//! The OpenTUI shell: sidebar, tabs, content and status.
//!
//! The shell is deliberately thin. It maps the semantic tree to OpenTUI widgets
//! and never interprets XML; the shared runtime will produce the tree later.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use opentui::prelude::*;

use crate::model::{self, AppEntry, FilesView, ShellInfo, Source};

const FS_APP: &str = "org.anthracite.fs";
/// The Files view's slot tag in the demo bundle. The shared runtime will read
/// this from the manifest; the spike maps two known views.
const FS_VIEW_TAG: &str = "anth-fs";
const ACCOUNTS_APP: &str = "org.anthracite.accounts";
const ACCOUNTS_VIEW_TAG: &str = "anth-accounts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Files,
    Accounts,
    Module,
}

fn kind_of(view: &OpenView) -> Kind {
    if view.app == FS_APP && view.tag == FS_VIEW_TAG {
        Kind::Files
    } else if view.app == ACCOUNTS_APP && view.tag == ACCOUNTS_VIEW_TAG {
        Kind::Accounts
    } else {
        Kind::Module
    }
}

fn is_files_app(app: &AppEntry) -> bool {
    app.app == FS_APP && app.tag == FS_VIEW_TAG
}

fn is_accounts_app(app: &AppEntry) -> bool {
    app.app == ACCOUNTS_APP && app.tag == ACCOUNTS_VIEW_TAG
}

fn is_files(view: &OpenView) -> bool {
    kind_of(view) == Kind::Files
}

fn is_accounts(view: &OpenView) -> bool {
    kind_of(view) == Kind::Accounts
}

#[derive(Clone, Debug)]
struct OpenView {
    key: String,
    app: String,
    label: String,
    tag: String,
    path: String,
}

struct State {
    shell: ShellInfo,
    open: Vec<OpenView>,
    active: Option<usize>,
    entries: Vec<model::FsEntry>,
    notice: Option<String>,
}

/// The live shell. Widgets are cheap handles, so cloning the shell is cheap and
/// closures can capture it.
#[derive(Clone)]
pub struct Ui {
    sidebar: Select,
    tabs: TabSelect,
    table: Table,
    panel: View,
    fallback: Text,
    status: Text,
    state: Rc<RefCell<State>>,
    source: Rc<dyn Source>,
    syncing: Rc<Cell<bool>>,
}

/// Builds the shell and opens the first Files view when the app is composed.
pub fn build(app: &App, source: Rc<dyn Source>) -> Ui {
    let shell = source.shell().unwrap_or_else(ShellInfo::offline);
    let theme = app.theme();

    let brand = Text::new(app, " Anthracite ")
        .bg(theme.accent)
        .fg(theme.background)
        .bold();
    let tabs = TabSelect::new(app)
        .options(Vec::<String>::new())
        .show_description(false)
        .show_underline(false)
        .grow(1.0);
    let header = View::new(app).row().child(&brand).child(&tabs);

    let sidebar = Select::new(app)
        .options(sidebar_labels(&shell))
        .show_description(false)
        .grow(1.0);
    let sidebar_panel = View::new(app)
        .border(BorderStyle::Rounded)
        .title(" Views ")
        .padding_x(1)
        .width(30)
        .highlight_focus()
        .child(&sidebar);

    let table = Table::new(app)
        .set_columns([
            Column::new("Name").width(ColumnWidth::Fill(2.0)),
            Column::new("Kind").width(ColumnWidth::Fill(1.0)),
            Column::new("Size")
                .width(ColumnWidth::Cells(10))
                .align(Alignment::Right),
        ])
        .striped(true)
        .grow(1.0);
    table.visible(false);
    let fallback = Text::new(app, "").fg(theme.muted);
    let panel = View::new(app)
        .border(BorderStyle::Rounded)
        .title(" Content ")
        .padding_x(1)
        .highlight_focus()
        .grow(1.0);
    panel.add(&table).add(&fallback);
    let body = View::new(app)
        .row()
        .gap(1)
        .grow(1.0)
        .child(&sidebar_panel)
        .child(&panel);

    let status = Text::new(app, "").fg(theme.muted);
    let help = Text::new(
        app,
        " q quit  r refresh  u up  x close  Tab focus  1-9 view",
    )
    .fg(theme.muted);
    app.root().add(&header).add(&body).add(&status).add(&help);

    let ui = Ui {
        sidebar,
        tabs,
        table,
        panel,
        fallback,
        status,
        state: Rc::new(RefCell::new(State {
            shell,
            open: Vec::new(),
            active: None,
            entries: Vec::new(),
            notice: None,
        })),
        source,
        syncing: Rc::new(Cell::new(false)),
    };
    ui.wire(app);
    ui.sync_sidebar();

    let first = {
        let state = ui.state.borrow();
        state
            .shell
            .apps
            .iter()
            .find(|app| is_files_app(app))
            .or_else(|| state.shell.apps.first())
            .map(|app| (app.key.clone(), is_files_app(app) || is_accounts_app(app)))
    };
    match first {
        Some((key, has_table)) => {
            ui.open_key(&key);
            if !has_table {
                ui.sidebar.focus();
            }
        }
        None => {
            ui.paint();
            ui.sidebar.focus();
        }
    }
    ui
}

fn sidebar_labels(shell: &ShellInfo) -> Vec<String> {
    if shell.apps.is_empty() {
        vec!["(no app views)".to_string()]
    } else {
        shell.apps.iter().map(|app| app.label.clone()).collect()
    }
}

impl Ui {
    fn wire(&self, app: &App) {
        let ui = self.clone();
        self.sidebar.on_select(move |_cx, index, _| {
            ui.open_index(index);
        });

        let ui = self.clone();
        self.tabs.on_change(move |_cx, index, _| {
            if ui.syncing.get() {
                return;
            }
            let mut state = ui.state.borrow_mut();
            if index < state.open.len() {
                state.active = Some(index);
                drop(state);
                ui.paint();
            }
        });

        let ui = self.clone();
        self.table.on_select(move |_cx, index| {
            let target = {
                let state = ui.state.borrow();
                state
                    .active
                    .and_then(|active| state.open.get(active).map(|view| (active, view)))
                    .filter(|(_, view)| is_files(view))
                    .and_then(|(active, _)| {
                        state
                            .entries
                            .get(index)
                            .and_then(|entry| entry.path.clone())
                            .map(|path| (active, path))
                    })
            };
            if let Some((active, path)) = target {
                {
                    let mut state = ui.state.borrow_mut();
                    if let Some(view) = state.open.get_mut(active) {
                        view.path = path;
                    }
                }
                ui.paint();
            }
        });

        let ui = self.clone();
        app.on_key(move |cx, key| {
            if key.matches("q") {
                cx.quit();
            } else if key.matches("r") {
                ui.refresh();
            } else if key.matches("u") || key.matches("backspace") {
                ui.up();
            } else if key.matches("x") {
                ui.close_active();
            } else if key.matches("?") {
                ui.show_notice("q quit · r refresh · u up · x close · Tab focus · 1-9 view");
            } else if let KeyCode::Char(character) = key.code {
                if let Some(digit) = character.to_digit(10) {
                    if digit >= 1 {
                        ui.open_index(digit as usize - 1);
                    }
                }
            }
        });
        app.on_key_capture(move |cx, key| {
            if key.matches("ctrl+c") {
                cx.quit();
            }
        });
    }

    fn open_index(&self, index: usize) {
        let key = self
            .state
            .borrow()
            .shell
            .apps
            .get(index)
            .map(|app| app.key.clone());
        if let Some(key) = key {
            self.open_key(&key);
        }
    }

    fn open_key(&self, key: &str) {
        let mut state = self.state.borrow_mut();
        let index = match state.open.iter().position(|view| view.key == key) {
            Some(index) => index,
            None => {
                let Some(app) = state.shell.apps.iter().find(|app| app.key == key).cloned() else {
                    return;
                };
                let path = if is_files_app(&app) {
                    "/".to_string()
                } else {
                    String::new()
                };
                state.open.push(OpenView {
                    key: app.key,
                    app: app.app,
                    label: app.label,
                    tag: app.tag,
                    path,
                });
                state.open.len() - 1
            }
        };
        state.active = Some(index);
        drop(state);
        self.paint();
        if self
            .state
            .borrow()
            .open
            .get(index)
            .is_some_and(|view| is_files(view) || is_accounts(view))
        {
            self.table.focus();
        }
    }

    fn close_active(&self) {
        let mut state = self.state.borrow_mut();
        let Some(active) = state.active else {
            return;
        };
        if active >= state.open.len() {
            return;
        }
        state.open.remove(active);
        state.active = if state.open.is_empty() {
            None
        } else {
            Some(active.min(state.open.len() - 1))
        };
        drop(state);
        self.paint();
        self.sidebar.focus();
    }

    fn refresh(&self) {
        match self.source.shell() {
            Ok(shell) => {
                {
                    let mut state = self.state.borrow_mut();
                    state.shell = shell;
                }
                self.sync_sidebar();
                self.paint();
                self.show_notice("refreshed");
            }
            Err(error) => {
                {
                    let mut state = self.state.borrow_mut();
                    state.shell = ShellInfo::offline(error.clone());
                }
                self.sync_sidebar();
                self.paint();
                self.show_notice(error);
            }
        }
    }

    fn show_notice(&self, notice: impl Into<String>) {
        let mut state = self.state.borrow_mut();
        state.notice = Some(notice.into());
        self.status.set_text(status_line(&state));
    }

    fn up(&self) {
        {
            let mut state = self.state.borrow_mut();
            let Some(active) = state.active else {
                return;
            };
            let Some(view) = state.open.get_mut(active) else {
                return;
            };
            if !is_files(view) || view.path == "/" {
                return;
            }
            view.path = model::parent_path(&view.path);
        }
        self.paint();
    }

    fn sync_sidebar(&self) {
        let labels = {
            let state = self.state.borrow();
            sidebar_labels(&state.shell)
        };
        self.sidebar.options(labels);
    }

    fn sync_tabs(&self, state: &State) {
        self.syncing.set(true);
        let labels: Vec<String> = state.open.iter().map(|view| view.label.clone()).collect();
        self.tabs.options(labels);
        if let Some(active) = state.active {
            if active < state.open.len() {
                self.tabs.select(active);
            }
        }
        self.syncing.set(false);
    }

    fn paint(&self) {
        let mut state = self.state.borrow_mut();
        self.sync_tabs(&state);

        let Some(active) = state.active else {
            state.entries.clear();
            self.table.visible(false);
            self.fallback.visible(true);
            self.fallback.set_text("Pick a view from the sidebar.");
            self.panel.title(" Content ");
            self.status.set_text(status_line(&state));
            return;
        };
        let Some(view) = state.open.get(active).cloned() else {
            return;
        };

        match kind_of(&view) {
            Kind::Files => {
                self.panel
                    .title(format!(" {} — {} ", view.label, view.path));
                match self.source.files(&view.path) {
                    Ok(files) => {
                        self.paint_files(&mut state, &files);
                        state.notice = None;
                    }
                    Err(error) => {
                        state.entries.clear();
                        self.table.visible(false);
                        self.fallback.visible(true);
                        self.fallback.set_text(format!(
                            "Could not read {}: {error}\n\nPress r to retry.",
                            view.path
                        ));
                    }
                }
            }
            Kind::Accounts => {
                self.panel.title(format!(" {} ", view.label));
                match self.source.users() {
                    Ok(users) => {
                        self.paint_accounts(&users);
                        state.notice = None;
                    }
                    Err(error) => {
                        state.entries.clear();
                        self.table.visible(false);
                        self.fallback.visible(true);
                        self.fallback.set_text(format!(
                            "Could not read accounts: {error}\n\nPress r to retry."
                        ));
                    }
                }
            }
            Kind::Module => {
                state.entries.clear();
                self.table.visible(false);
                self.fallback.visible(true);
                self.fallback.set_text(format!(
                    "{} is a Web module.\n\nThe TUI renders declarative views; this contribution is not one yet.\n\nPress x to close the tab.",
                    view.label
                ));
                self.panel.title(format!(" {} ", view.label));
            }
        }
        self.status.set_text(status_line(&state));
    }

    fn paint_files(&self, state: &mut State, files: &FilesView) {
        state.entries = files.entries.clone();
        self.table.set_columns([
            Column::new("Name").width(ColumnWidth::Fill(2.0)),
            Column::new("Kind").width(ColumnWidth::Fill(1.0)),
            Column::new("Size")
                .width(ColumnWidth::Cells(10))
                .align(Alignment::Right),
        ]);
        self.table.set_rows(files.rows());
        if files.entries.is_empty() {
            self.table.select(None);
        } else {
            self.table.select(Some(0));
        }
        self.table.visible(true);
        self.fallback.visible(false);
        self.fallback.set_text("");
    }

    fn paint_accounts(&self, users: &model::UsersView) {
        self.table.set_columns([
            Column::new("Name").width(ColumnWidth::Cells(14)),
            Column::new("UID")
                .width(ColumnWidth::Cells(6))
                .align(Alignment::Right),
            Column::new("GID")
                .width(ColumnWidth::Cells(6))
                .align(Alignment::Right),
            Column::new("Home").width(ColumnWidth::Fill(2.0)),
            Column::new("Shell").width(ColumnWidth::Cells(12)),
        ]);
        self.table.set_rows(users.rows());
        if users.users.is_empty() {
            self.table.select(None);
        } else {
            self.table.select(Some(0));
        }
        self.table.visible(true);
        self.fallback.visible(false);
        self.fallback.set_text("");
    }
}

fn status_line(state: &State) -> String {
    let mut line = format!(
        " engine {} · {} · {} app(s)",
        state.shell.engine,
        state.shell.health,
        state.shell.apps.len()
    );
    if state.shell.degraded > 0 {
        line.push_str(&format!(" · {} degraded", state.shell.degraded));
    }
    if let Some(view) = state.active.and_then(|index| state.open.get(index)) {
        match kind_of(view) {
            Kind::Files => line.push_str(&format!(" · {}", view.path)),
            Kind::Accounts => line.push_str(&format!(" · {}", view.label)),
            Kind::Module => line.push_str(&format!(" · {}", view.app)),
        }
    }
    if let Some(notice) = &state.notice {
        line.push_str(&format!(" · {notice}"));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AppEntry, FsEntry};
    use opentui::testing::TestApp;

    struct Fixture;

    impl Source for Fixture {
        fn shell(&self) -> Result<ShellInfo, String> {
            Ok(ShellInfo {
                engine: "0.8.2".to_string(),
                protocol: 1,
                health: "ready".to_string(),
                apps: vec![
                    AppEntry {
                        key: "org.anthracite.fs#anth-fs".to_string(),
                        app: FS_APP.to_string(),
                        label: "Files".to_string(),
                        tag: FS_VIEW_TAG.to_string(),
                    },
                    AppEntry {
                        key: "org.anthracite.proc#processes".to_string(),
                        app: "org.anthracite.proc".to_string(),
                        label: "Processes".to_string(),
                        tag: "processes".to_string(),
                    },
                    AppEntry {
                        key: "org.anthracite.accounts#anth-accounts".to_string(),
                        app: ACCOUNTS_APP.to_string(),
                        label: "Accounts".to_string(),
                        tag: ACCOUNTS_VIEW_TAG.to_string(),
                    },
                ],
                degraded: 0,
            })
        }

        fn files(&self, path: &str) -> Result<FilesView, String> {
            match path {
                "/" => Ok(FilesView {
                    path: "/".to_string(),
                    entries: vec![
                        FsEntry {
                            name: "boot".to_string(),
                            kind: "dir".to_string(),
                            size: 0,
                            path: Some("/boot".to_string()),
                        },
                        FsEntry {
                            name: "etc".to_string(),
                            kind: "dir".to_string(),
                            size: 0,
                            path: Some("/etc".to_string()),
                        },
                        FsEntry {
                            name: "notes.txt".to_string(),
                            kind: "file".to_string(),
                            size: 12,
                            path: None,
                        },
                    ],
                }),
                "/boot" => Ok(FilesView {
                    path: "/boot".to_string(),
                    entries: vec![FsEntry {
                        name: "vmlinuz".to_string(),
                        kind: "file".to_string(),
                        size: 4096,
                        path: None,
                    }],
                }),
                other => Err(format!("no fixture for {other}")),
            }
        }

        fn users(&self) -> Result<model::UsersView, String> {
            Ok(model::UsersView {
                users: vec![
                    model::User {
                        name: "root".to_string(),
                        uid: 0,
                        gid: 0,
                        home: "/root".to_string(),
                        shell: "/bin/sh".to_string(),
                        system: true,
                    },
                    model::User {
                        name: "operator".to_string(),
                        uid: 1000,
                        gid: 1000,
                        home: "/home/operator".to_string(),
                        shell: "/bin/sh".to_string(),
                        system: false,
                    },
                ],
            })
        }
    }

    #[test]
    fn the_shell_paints_the_sidebar_tabs_and_table() {
        let app = TestApp::new(100, 30);
        let _ui = build(&app, Rc::new(Fixture));
        let text = app.render().text();
        assert!(text.contains("Anthracite"), "{text}");
        assert!(text.contains("Views"), "{text}");
        assert!(text.contains("Files"), "{text}");
        assert!(text.contains("Name"), "{text}");
        assert!(text.contains("boot"), "{text}");
        assert!(text.contains("folder"), "{text}");
    }

    #[test]
    fn enter_opens_a_directory() {
        let app = TestApp::new(100, 30);
        let ui = build(&app, Rc::new(Fixture));
        ui.table.focus();
        app.press("enter");
        let text = app.render().text();
        assert!(text.contains("/boot"), "{text}");
        assert!(text.contains("vmlinuz"), "{text}");
    }

    #[test]
    fn a_web_module_degrades_to_an_explicit_message() {
        let app = TestApp::new(100, 30);
        let ui = build(&app, Rc::new(Fixture));
        ui.open_index(1);
        let text = app.render().text();
        assert!(text.contains("Web module"), "{text}");
        assert!(text.contains("Processes"), "{text}");
    }

    #[test]
    fn accounts_render_as_a_second_live_view() {
        let app = TestApp::new(100, 30);
        let ui = build(&app, Rc::new(Fixture));
        ui.open_index(2);
        let text = app.render().text();
        assert!(text.contains("Accounts"), "{text}");
        assert!(text.contains("UID"), "{text}");
        assert!(text.contains("operator"), "{text}");
        assert!(text.contains("/home/operator"), "{text}");
    }

    #[test]
    fn q_quits() {
        let app = TestApp::new(100, 30);
        let _ui = build(&app, Rc::new(Fixture));
        app.press("q");
        assert!(app.is_quitting());
    }

    struct Offline;

    impl Source for Offline {
        fn shell(&self) -> Result<ShellInfo, String> {
            Err("cannot reach the engine".to_string())
        }

        fn files(&self, _path: &str) -> Result<FilesView, String> {
            Err("cannot reach the engine".to_string())
        }

        fn users(&self) -> Result<model::UsersView, String> {
            Err("cannot reach the engine".to_string())
        }
    }

    #[test]
    fn an_unreachable_engine_still_draws_the_shell() {
        let app = TestApp::new(100, 30);
        let _ui = build(&app, Rc::new(Offline));
        let text = app.render().text();
        assert!(text.contains("Anthracite"), "{text}");
        assert!(text.contains("Pick a view"), "{text}");
        assert!(text.contains("unreachable"), "{text}");
    }
}
