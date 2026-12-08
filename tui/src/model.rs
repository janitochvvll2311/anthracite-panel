//! The data the TUI reads from the engine and the semantic tree it renders.
//!
//! The TUI is a client: it speaks the engine's HTTP-over-Unix-socket API, the
//! same surface `anth` uses. The spike maps a file listing to the semantic tree;
//! the shared wasm runtime will replace this adapter in a later phase.

use std::path::PathBuf;

use anth_cli::Client;
use anth_contract::CompositionView;
use serde::Deserialize;

/// One app view the shell can open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppEntry {
    /// `<app-id>#<slot-tag>`; stable across refreshes.
    pub key: String,
    pub app: String,
    pub label: String,
    pub tag: String,
}

/// What the shell line needs.
#[derive(Clone, Debug)]
pub struct ShellInfo {
    pub engine: String,
    pub protocol: u32,
    pub health: String,
    pub apps: Vec<AppEntry>,
    pub degraded: usize,
}

impl ShellInfo {
    pub fn offline(message: impl Into<String>) -> Self {
        Self {
            engine: "unreachable".to_string(),
            protocol: 0,
            health: message.into(),
            apps: Vec::new(),
            degraded: 0,
        }
    }
}

/// One directory entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsEntry {
    pub name: String,
    pub kind: String,
    pub size: u64,
    /// A directory's destination; files and links have none.
    pub path: Option<String>,
}

/// A listing plus the path it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesView {
    pub path: String,
    pub entries: Vec<FsEntry>,
}

impl FilesView {
    pub fn rows(&self) -> Vec<Vec<String>> {
        self.entries
            .iter()
            .map(|entry| {
                vec![
                    entry.name.clone(),
                    kind_label(&entry.kind).to_string(),
                    match entry.kind.as_str() {
                        "dir" => "—".to_string(),
                        _ => format_size(entry.size),
                    },
                ]
            })
            .collect()
    }
}

/// One account from the demo accounts app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub uid: u32,
    pub gid: u32,
    pub home: String,
    pub shell: String,
    pub system: bool,
}

/// The accounts listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsersView {
    pub users: Vec<User>,
}

impl UsersView {
    pub fn rows(&self) -> Vec<Vec<String>> {
        self.users
            .iter()
            .map(|user| {
                vec![
                    user.name.clone(),
                    user.uid.to_string(),
                    user.gid.to_string(),
                    user.home.clone(),
                    user.shell.clone(),
                ]
            })
            .collect()
    }
}

/// The data source the shell depends on. Tests provide a fixture.
pub trait Source {
    fn shell(&self) -> Result<ShellInfo, String>;
    fn files(&self, path: &str) -> Result<FilesView, String>;
    fn users(&self) -> Result<UsersView, String>;
}

/// The engine client over its Unix socket.
pub struct SocketSource {
    socket: PathBuf,
}

impl SocketSource {
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }
}

impl Source for SocketSource {
    fn shell(&self) -> Result<ShellInfo, String> {
        let client = Client::new(&self.socket);
        let version: VersionView = client
            .get_typed("/api/engine/version")
            .map_err(|error| error.to_string())?;
        let health: HealthView = client
            .get_typed("/api/health")
            .map_err(|error| error.to_string())?;
        let composition: CompositionView = client
            .get_typed("/api/engine/composition")
            .map_err(|error| error.to_string())?;
        let apps = app_entries(&composition);
        Ok(ShellInfo {
            engine: version.engine,
            protocol: version.protocol,
            health: health.status,
            apps,
            degraded: composition.surface.degraded.len(),
        })
    }

    fn files(&self, path: &str) -> Result<FilesView, String> {
        let client = Client::new(&self.socket);
        let query: String = form_urlencoded::byte_serialize(path.as_bytes()).collect();
        let page: FilesPage = client
            .get_typed(&format!("/api/apps/org.anthracite.fs/files?path={query}"))
            .map_err(|error| error.to_string())?;
        let entries = page
            .entries
            .into_iter()
            .map(|entry| FsEntry {
                path: (entry.kind == "dir").then(|| join_path(path, &entry.name)),
                name: entry.name,
                kind: entry.kind,
                size: entry.size,
            })
            .collect();
        Ok(FilesView {
            path: path.to_string(),
            entries,
        })
    }

    fn users(&self) -> Result<UsersView, String> {
        let client = Client::new(&self.socket);
        let users: Vec<RawUser> = client
            .get_typed("/api/apps/org.anthracite.accounts/users")
            .map_err(|error| error.to_string())?;
        Ok(UsersView {
            users: users
                .into_iter()
                .map(|user| User {
                    name: user.name,
                    uid: user.uid,
                    gid: user.gid,
                    home: user.home,
                    shell: user.shell,
                    system: user.system,
                })
                .collect(),
        })
    }
}

#[derive(Deserialize)]
struct VersionView {
    engine: String,
    protocol: u32,
}

#[derive(Deserialize)]
struct HealthView {
    status: String,
}

#[derive(Deserialize)]
struct FilesPage {
    #[serde(default)]
    entries: Vec<RawEntry>,
}

#[derive(Deserialize)]
struct RawEntry {
    name: String,
    kind: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct RawUser {
    name: String,
    uid: u32,
    gid: u32,
    home: String,
    shell: String,
    #[serde(default)]
    system: bool,
}

fn app_entries(composition: &CompositionView) -> Vec<AppEntry> {
    let mut entries = Vec::new();
    for app in &composition.surface.apps {
        let id = app.id.to_string();
        let mut contributed = false;
        for slot in &app.slots {
            if slot.id != "panel.view" || slot.hidden {
                continue;
            }
            contributed = true;
            entries.push(AppEntry {
                key: format!("{id}#{}", slot.tag),
                app: id.clone(),
                label: slot.label.clone(),
                tag: slot.tag.clone(),
            });
        }
        if !contributed {
            entries.push(AppEntry {
                key: format!("{id}#"),
                app: id.clone(),
                label: id.clone(),
                tag: String::new(),
            });
        }
    }
    entries
}

pub fn join_path(base: &str, name: &str) -> String {
    if base == "/" {
        format!("/{name}")
    } else {
        format!("{base}/{name}")
    }
}

pub fn parent_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(index) => trimmed[..index].to_string(),
    }
}

pub fn format_size(size: u64) -> String {
    if size < 1024 {
        format!("{size} B")
    } else if size < 1024 * 1024 {
        format!("{:.1} KiB", size as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", size as f64 / (1024.0 * 1024.0))
    }
}

pub fn kind_label(kind: &str) -> &str {
    match kind {
        "dir" => "folder",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_within_the_root() {
        assert_eq!(parent_path("/"), "/");
        assert_eq!(parent_path("/home"), "/");
        assert_eq!(parent_path("/home/operator"), "/home");
        assert_eq!(parent_path("/home/operator/"), "/home");
        assert_eq!(join_path("/", "etc"), "/etc");
        assert_eq!(join_path("/home", "operator"), "/home/operator");
    }

    #[test]
    fn sizes_use_binary_units() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1536), "1.5 KiB");
        assert_eq!(format_size(2 * 1024 * 1024), "2.0 MiB");
    }

    #[test]
    fn a_listing_maps_to_table_rows() {
        let view = FilesView {
            path: "/".to_string(),
            entries: vec![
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
        };
        assert_eq!(
            view.rows(),
            vec![
                vec!["etc".to_string(), "folder".to_string(), "—".to_string()],
                vec![
                    "notes.txt".to_string(),
                    "file".to_string(),
                    "12 B".to_string()
                ]
            ]
        );
    }

    #[test]
    fn users_map_to_table_rows() {
        let view = UsersView {
            users: vec![User {
                name: "operator".to_string(),
                uid: 1000,
                gid: 1000,
                home: "/home/operator".to_string(),
                shell: "/bin/sh".to_string(),
                system: false,
            }],
        };
        assert_eq!(
            view.rows(),
            vec![vec![
                "operator".to_string(),
                "1000".to_string(),
                "1000".to_string(),
                "/home/operator".to_string(),
                "/bin/sh".to_string()
            ]]
        );
    }
}
