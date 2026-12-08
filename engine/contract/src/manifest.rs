//! The manifest: an index of interfaces, routes, slots and limits.
//!
//! It carries no types — those live in WIT — and nothing in it is trusted until
//! the composer resolves it and the operator approves the resulting grant. What
//! is checked here is everything that can be checked without a component: names,
//! paths, duplicates and the rules that keep a manifest internally consistent.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::id::{is_kebab, is_sha256, parse_version, AppId, InterfaceId, Namespace};
use crate::Risk;

/// The manifest schema this version speaks.
pub const MANIFEST_VERSION: u32 = 2;
/// The service/hybrid schema. v2 apps stay valid unchanged.
pub const SERVICE_MANIFEST_VERSION: u32 = 3;
/// The service-intent schema: `roots`, `listen`, `egress` and `{broker}`.
pub const SERVICE_INTENT_MANIFEST_VERSION: u32 = 4;

/// The verbs a route may declare. `OPTIONS` belongs to the engine.
pub const ROUTE_METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"];

/// Subcommands of `anth app`. An alias may not shadow them, because
/// `anth app list` must mean one thing. A verb never collides: it is always the
/// second token, as in `anth app notes list`.
pub const RESERVED_ALIASES: &[&str] = &[
    "list", "show", "install", "upgrade", "approve", "revoke", "enable", "disable", "remove",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub manifest_version: u32,
    pub app: AppSection,
    #[serde(default)]
    pub requires: Option<RequiresSection>,
    #[serde(default)]
    pub wasm: Option<WasmSection>,
    #[serde(default)]
    pub service: Option<ServiceSection>,
    #[serde(default)]
    pub export: Vec<ExportSection>,
    #[serde(default)]
    pub import: Vec<ImportSection>,
    #[serde(default)]
    pub route: Vec<RouteSection>,
    #[serde(default)]
    pub slot: Vec<SlotSection>,
    /// A declarative UI document and its per-component behaviour modules.
    /// Optional: apps that only ship Web modules keep working.
    #[serde(default)]
    pub ui: Option<UiSection>,
    #[serde(default)]
    pub cli: Vec<CliSection>,
    #[serde(default)]
    pub limits: LimitsSection,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppSection {
    pub id: String,
    #[serde(default)]
    pub alias: Option<String>,
    pub namespace: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// A representative icon: a name from the panel's set, or an asset path
    /// paired with `icon-sha256`.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default, rename = "icon-sha256")]
    pub icon_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequiresSection {
    #[serde(default)]
    pub engine: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WasmSection {
    pub path: String,
    pub sha256: String,
}

/// A native child process. v3 only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceSection {
    pub path: String,
    pub sha256: String,
    pub class: ServiceClass,
    pub argv: Vec<String>,
    /// v4: the filesystem roots the service may touch, `:ro` for read-only.
    #[serde(default)]
    pub roots: Vec<String>,
    /// v4: the listeners the service intends to bind.
    #[serde(default)]
    pub listen: Vec<String>,
    /// v4: where the service intends to connect. Intent until L2.
    #[serde(default)]
    pub egress: Vec<String>,
}

impl ServiceSection {
    /// Whether the service argv asks for the broker socket.
    pub fn uses_broker(&self) -> bool {
        self.argv.iter().any(|arg| arg.contains("{broker}"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceClass {
    Exec,
    Socket,
    Device,
    Admin,
    Host,
}

impl ServiceClass {
    pub const ALL: &'static [ServiceClass] = &[
        ServiceClass::Exec,
        ServiceClass::Socket,
        ServiceClass::Device,
        ServiceClass::Admin,
        ServiceClass::Host,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exec => "exec",
            Self::Socket => "socket",
            Self::Device => "device",
            Self::Admin => "admin",
            Self::Host => "host",
        }
    }

    /// The risk a service adds to its app and to every consumer of its exports.
    pub const fn risk(self) -> Risk {
        match self {
            Self::Socket | Self::Device | Self::Admin => Risk::Admin,
            Self::Exec | Self::Host => Risk::Host,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportTarget {
    #[default]
    Wasm,
    Service,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportSection {
    pub interface: String,
    /// Required when the app has both `[wasm]` and `[service]`; otherwise it is
    /// inferred from the half that exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<ExportTarget>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportSection {
    pub interface: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteTransport {
    /// A buffered JSON response, or a chunked body when `stream = true`.
    #[default]
    Http,
    /// A WebSocket upgrade whose downstream is the route's stream.
    Websocket,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteSection {
    pub method: String,
    pub path: String,
    pub call: String,
    /// The call returns a stream (§20). The response is chunked bytes instead of
    /// a JSON document; the function and its result shape are checked against
    /// `wit/` at install time.
    #[serde(default)]
    pub stream: bool,
    /// `http` (default) or `websocket`. A WebSocket route must also be a stream.
    #[serde(default)]
    pub transport: RouteTransport,
    /// HTTP only: each stream chunk is one JSON event, served as
    /// `text/event-stream` (§20). A record stream must set this.
    #[serde(default)]
    pub events: bool,
    /// A WebSocket route may name the call that receives client binary frames
    /// (§20). The frame becomes `data: list<u8>` next to the query input.
    #[serde(default)]
    pub write: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotSection {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub icon: Option<String>,
    /// Hash when `icon` is an asset path instead of a name.
    #[serde(default, rename = "icon-sha256")]
    pub icon_sha256: Option<String>,
    #[serde(default)]
    pub order: i64,
    /// Hidden contributions can still be opened by other views of the same app,
    /// but the panel does not list them in its navigation.
    #[serde(default)]
    pub hidden: bool,
    /// `<app-id>#<slot-tag>` of the view this contribution appears under, as a
    /// sub-tab.
    #[serde(default)]
    pub parent: Option<String>,
    /// Sub-tab label when this slot is the parent of a group; defaults to
    /// `label`.
    #[serde(default)]
    pub tab: Option<String>,
    /// View tag this FAB is scoped to; absent means every view of the app.
    #[serde(default)]
    pub view: Option<String>,
    /// FAB actions. A FAB has one or more; each opens a modal or sends a local
    /// action to the active view.
    #[serde(default)]
    pub actions: Vec<FabAction>,
    pub tag: String,
    /// Empty for a declarative `panel.fab`.
    #[serde(default)]
    pub module: String,
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FabAction {
    pub label: String,
    #[serde(default)]
    pub icon: Option<String>,
    /// Hash when `icon` is an asset path instead of a name.
    #[serde(default, rename = "icon-sha256")]
    pub icon_sha256: Option<String>,
    pub tag: String,
    /// Modal tag of the same app.
    #[serde(default)]
    pub target: Option<String>,
    /// Local action tag delivered to the active view.
    #[serde(default)]
    pub action: Option<String>,
    /// The panel opens a file picker and delivers the selected files with the
    /// local action. Only valid with `action`.
    #[serde(default)]
    pub files: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CliSection {
    pub call: String,
    pub verb: String,
}

/// The declarative UI document (§32). The engine validates the shape and the
/// hashes and serves the bytes; it never interprets the XML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSection {
    /// The UI schema major version. This engine speaks 1.
    pub schema: u32,
    /// The XML document, relative to the bundle root and under `ui/`.
    pub source: String,
    pub sha256: String,
    /// Per-component behaviour modules. Optional.
    #[serde(default)]
    pub behavior: Vec<UiBehaviorSection>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiBehaviorSection {
    /// The component the module handles, e.g. `confirm-button`.
    pub component: String,
    /// The wasm module, relative to the bundle root and under `ui/`.
    pub source: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct LimitsSection {
    #[serde(default)]
    pub fuel: Option<u64>,
    #[serde(default)]
    pub memory_pages: Option<u32>,
    #[serde(default)]
    pub wall_ms: Option<u64>,
    #[serde(default)]
    pub bytes_total: Option<u64>,
    #[serde(default)]
    pub bytes_per_sec: Option<u64>,
}

impl Manifest {
    /// Every icon asset declared by the app, its slots or its FAB actions,
    /// with the pinned hash. Names are not assets and are skipped.
    pub fn icon_assets(&self) -> Vec<(&str, &str)> {
        let mut assets = Vec::new();
        if let (Some(icon), Some(hash)) = (&self.app.icon, &self.app.icon_sha256) {
            assets.push((icon.as_str(), hash.as_str()));
        }
        for slot in &self.slot {
            if let (Some(icon), Some(hash)) = (&slot.icon, &slot.icon_sha256) {
                assets.push((icon.as_str(), hash.as_str()));
            }
            for action in &slot.actions {
                if let (Some(icon), Some(hash)) = (&action.icon, &action.icon_sha256) {
                    assets.push((icon.as_str(), hash.as_str()));
                }
            }
        }
        assets
    }

    /// The hash of any path the bundle may serve: a UI module, a declarative UI
    /// document, a UI behaviour module or an icon asset.
    pub fn asset_sha256(&self, path: &str) -> Option<&str> {
        if let Some(ui) = &self.ui {
            if ui.source == path {
                return Some(ui.sha256.as_str());
            }
            if let Some(behavior) = ui.behavior.iter().find(|item| item.source == path) {
                return Some(behavior.sha256.as_str());
            }
        }
        self.slot
            .iter()
            .find(|slot| slot.module == path)
            .map(|slot| slot.sha256.as_str())
            .or_else(|| {
                self.icon_assets()
                    .into_iter()
                    .find_map(|(icon, hash)| (icon == path).then_some(hash))
            })
    }

    /// Parses a manifest from TOML. Unknown keys are errors, not warnings.
    #[cfg(feature = "parse")]
    pub fn parse(text: &str) -> Result<Self, Error> {
        toml::from_str(text)
            .map_err(|error| Error::invalid(format!("the manifest is not valid TOML: {error}")))
    }

    /// The short name the CLI uses: the alias, or the id's last label when that
    /// label is not a reserved command. `None` means the CLI must use the full
    /// id, which is better than a short name that means something else.
    pub fn cli_name(&self) -> Option<&str> {
        if let Some(alias) = &self.app.alias {
            return Some(alias.as_str());
        }
        let last = self.app.id.rsplit('.').next()?;
        if RESERVED_ALIASES.contains(&last) {
            None
        } else {
            Some(last)
        }
    }

    /// The half that implements an export. Validation rejects the ambiguous
    /// hybrid case where both halves exist and `target` is omitted.
    pub fn export_target(&self, export: &ExportSection) -> ExportTarget {
        export.target.unwrap_or_else(|| {
            if self.wasm.is_none() && self.service.is_some() {
                ExportTarget::Service
            } else {
                ExportTarget::Wasm
            }
        })
    }

    /// The half that implements an exported interface, if it is exported.
    pub fn interface_target(&self, interface: &str) -> Option<ExportTarget> {
        self.export
            .iter()
            .find(|export| export.interface == interface)
            .map(|export| self.export_target(export))
    }

    /// The risk the declared service class adds, independent of imports.
    pub fn service_risk(&self) -> Risk {
        self.service
            .as_ref()
            .map(|service| service.class.risk())
            .unwrap_or(Risk::Read)
    }

    /// Every rule that does not need a component or the catalog.
    pub fn validate(&self) -> Result<(), Error> {
        if !matches!(
            self.manifest_version,
            MANIFEST_VERSION | SERVICE_MANIFEST_VERSION | SERVICE_INTENT_MANIFEST_VERSION
        ) {
            return Err(Error::invalid(format!(
                "manifest_version {} is not supported; this engine speaks \
                 {MANIFEST_VERSION}, {SERVICE_MANIFEST_VERSION} and \
                 {SERVICE_INTENT_MANIFEST_VERSION}",
                self.manifest_version
            )));
        }
        if self.manifest_version == MANIFEST_VERSION && self.service.is_some() {
            return Err(Error::invalid("`[service]` needs `manifest_version = 3`"));
        }
        if self.manifest_version >= SERVICE_MANIFEST_VERSION
            && self.wasm.is_none()
            && self.service.is_none()
        {
            return Err(Error::invalid(format!(
                "a v{} app needs a `[wasm]` component, a `[service]`, or both",
                self.manifest_version
            )));
        }
        if let Some(service) = &self.service {
            check_service(service, self.manifest_version)?;
        }

        AppId::parse(&self.app.id)?;
        parse_version(&self.app.version)?;
        check_icon(
            self.app.icon.as_deref(),
            self.app.icon_sha256.as_deref(),
            "app icon",
        )?;
        if let Some(ui) = &self.ui {
            check_ui(ui)?;
        }
        if let Some(alias) = &self.app.alias {
            if !is_kebab(alias) {
                return Err(Error::invalid(format!(
                    "`{alias}` is not a valid CLI alias"
                )));
            }
            if RESERVED_ALIASES.contains(&alias.as_str()) {
                return Err(Error::invalid(format!("`{alias}` is a reserved command")));
            }
        }
        let (ns, pkg) = self.app.namespace.split_once(':').ok_or_else(|| {
            Error::invalid(format!(
                "`{}` is not a WIT package of the form namespace:package",
                self.app.namespace
            ))
        })?;
        if !is_kebab(ns) || !is_kebab(pkg) {
            return Err(Error::invalid(format!(
                "`{}` is not a valid WIT package",
                self.app.namespace
            )));
        }
        if Namespace::of(ns) == Namespace::Engine {
            return Err(Error::invalid(format!(
                "`{}` uses the engine's `anth` namespace; an app owns its own",
                self.app.namespace
            )));
        }

        let hybrid = self.wasm.is_some() && self.service.is_some();
        let mut wasm_exports = 0usize;
        let mut service_exports = 0usize;
        let mut exports = Vec::with_capacity(self.export.len());
        for export in &self.export {
            let id = InterfaceId::parse(&export.interface)?;
            if id.namespace_kind() == Namespace::Engine {
                return Err(Error::invalid(format!(
                    "`{}` is part of the native set; an app cannot export it",
                    export.interface
                )));
            }
            if id.package_id() != self.app.namespace {
                return Err(Error::invalid(format!(
                    "`{}` is exported but does not live under `{}`",
                    export.interface, self.app.namespace
                )));
            }
            if exports.contains(&export.interface) {
                return Err(Error::invalid(format!(
                    "`{}` is exported twice",
                    export.interface
                )));
            }
            let target = match export.target {
                Some(ExportTarget::Service) if self.manifest_version == MANIFEST_VERSION => {
                    return Err(Error::invalid(format!(
                        "`{}` is a service export; it needs `manifest_version = 3`",
                        export.interface
                    )));
                }
                Some(target) => target,
                None if hybrid => {
                    return Err(Error::invalid(format!(
                        "hybrid `[[export]]` `{}` must declare `target = \"wasm\"` or `target = \"service\"`",
                        export.interface
                    )));
                }
                None if self.wasm.is_none() && self.service.is_none() => {
                    return Err(Error::invalid(
                        "an app with `[[export]]` needs a `[wasm]` component",
                    ));
                }
                None if self.wasm.is_none() => ExportTarget::Service,
                None => ExportTarget::Wasm,
            };
            match target {
                ExportTarget::Wasm if self.wasm.is_none() => {
                    return Err(Error::invalid(format!(
                        "`{}` is a wasm export but the app has no `[wasm]`",
                        export.interface
                    )));
                }
                ExportTarget::Service if self.service.is_none() => {
                    return Err(Error::invalid(format!(
                        "`{}` is a service export but the app has no `[service]`",
                        export.interface
                    )));
                }
                ExportTarget::Wasm => wasm_exports += 1,
                ExportTarget::Service => service_exports += 1,
            }
            exports.push(export.interface.clone());
        }

        let mut imports = Vec::with_capacity(self.import.len());
        for import in &self.import {
            InterfaceId::parse(&import.interface)?;
            if imports.contains(&import.interface) {
                return Err(Error::invalid(format!(
                    "`{}` is imported twice",
                    import.interface
                )));
            }
            imports.push(import.interface.clone());
        }

        if self.wasm.is_some() && wasm_exports == 0 {
            return Err(Error::invalid(
                "a `[wasm]` section needs at least one wasm `[[export]]`",
            ));
        }
        if self.service.is_some() && service_exports == 0 {
            return Err(Error::invalid(
                "a `[service]` section needs at least one service `[[export]]`",
            ));
        }
        if let Some(wasm) = &self.wasm {
            check_relative(&wasm.path, "wasm path")?;
            if !wasm.path.ends_with(".wasm") {
                return Err(Error::invalid(format!(
                    "`{}` is not a .wasm file",
                    wasm.path
                )));
            }
            if !is_sha256(&wasm.sha256) {
                return Err(Error::invalid("the wasm `sha256` is not 64 lowercase hex"));
            }
        }

        let mut routes = Vec::with_capacity(self.route.len());
        for route in &self.route {
            if !ROUTE_METHODS.contains(&route.method.as_str()) {
                return Err(Error::invalid(format!(
                    "`{}` is not a route method; use one of {ROUTE_METHODS:?}",
                    route.method
                )));
            }
            check_route_path(&route.path)?;
            if route.stream && route.method == "HEAD" {
                return Err(Error::invalid(format!(
                    "route `{}` is a stream and cannot answer HEAD",
                    route.path
                )));
            }
            if route.transport == RouteTransport::Websocket {
                if !route.stream {
                    return Err(Error::invalid(format!(
                        "route `{}` is a WebSocket and must also be `stream = true`",
                        route.path
                    )));
                }
                if route.method != "GET" {
                    return Err(Error::invalid(format!(
                        "route `{}` is a WebSocket and must use GET",
                        route.path
                    )));
                }
            }
            if route.events {
                if !route.stream {
                    return Err(Error::invalid(format!(
                        "route `{}` declares `events` and must also be `stream = true`",
                        route.path
                    )));
                }
                if route.transport == RouteTransport::Websocket {
                    return Err(Error::invalid(format!(
                        "route `{}` is a WebSocket; SSE events are HTTP only",
                        route.path
                    )));
                }
            }
            if let Some(write) = &route.write {
                if route.transport != RouteTransport::Websocket {
                    return Err(Error::invalid(format!(
                        "route `{}` declares `write` but is not a WebSocket",
                        route.path
                    )));
                }
                let (write_id, _) = parse_call(write)?;
                if !exports.iter().any(|export| export == &write_id) {
                    return Err(Error::invalid(format!(
                        "route `{}` writes through `{}`, which the manifest does not export",
                        route.path, write_id
                    )));
                }
            }
            let (id, function) = parse_call(&route.call)?;
            if !exports.iter().any(|export| export == &id) {
                return Err(Error::invalid(format!(
                    "route `{}` calls `{}`, which the manifest does not export",
                    route.path, id
                )));
            }
            let _ = function;
            let key = (route.method.clone(), route.path.clone());
            if routes.contains(&key) {
                return Err(Error::invalid(format!(
                    "{} {} is declared twice",
                    route.method, route.path
                )));
            }
            routes.push(key);
        }

        let mut slots = Vec::with_capacity(self.slot.len());
        let mut view_tags = HashSet::new();
        let mut modal_tags = HashSet::new();
        let mut fabs: Vec<(Option<String>, Vec<String>)> = Vec::new();
        for slot in &self.slot {
            if !is_slot_id(&slot.id) {
                return Err(Error::invalid(format!(
                    "`{}` is not a valid slot id",
                    slot.id
                )));
            }
            if !is_kebab(&slot.tag) {
                return Err(Error::invalid(format!("`{}` is not a valid tag", slot.tag)));
            }
            check_icon(
                slot.icon.as_deref(),
                slot.icon_sha256.as_deref(),
                "slot icon",
            )?;
            let is_fab = slot.id == "panel.fab";
            let is_modal = slot.id == "panel.modal";
            if is_fab {
                if !slot.module.is_empty() || !slot.sha256.is_empty() {
                    return Err(Error::invalid(
                        "a `panel.fab` is declarative and has no module",
                    ));
                }
                if slot.actions.is_empty() {
                    return Err(Error::invalid("a `panel.fab` needs at least one action"));
                }
                if slot.actions.len() > 1 {
                    check_action_label(&slot.label)?;
                }
                if slot.parent.is_some() || slot.tab.is_some() {
                    return Err(Error::invalid(
                        "a `panel.fab` cannot be grouped or declare a tab label",
                    ));
                }
                if let Some(view) = slot.view.as_deref() {
                    if !is_kebab(view) {
                        return Err(Error::invalid(format!(
                            "`{view}` is not a valid FAB view tag"
                        )));
                    }
                }
                let mut action_tags = HashSet::new();
                let mut targets = Vec::new();
                for action in &slot.actions {
                    if !is_kebab(&action.tag) {
                        return Err(Error::invalid(format!(
                            "`{}` is not a valid FAB action tag",
                            action.tag
                        )));
                    }
                    if !action_tags.insert(action.tag.clone()) {
                        return Err(Error::invalid(format!(
                            "FAB action `{}` is declared twice",
                            action.tag
                        )));
                    }
                    check_action_label(&action.label)?;
                    check_icon(
                        action.icon.as_deref(),
                        action.icon_sha256.as_deref(),
                        "FAB action icon",
                    )?;
                    match (action.target.as_deref(), action.action.as_deref()) {
                        (Some(target), None) => {
                            if !is_kebab(target) {
                                return Err(Error::invalid(format!(
                                    "`{target}` is not a valid modal target"
                                )));
                            }
                            targets.push(target.to_string());
                        }
                        (None, Some(action)) => {
                            if !is_kebab(action) {
                                return Err(Error::invalid(format!(
                                    "`{action}` is not a valid local action"
                                )));
                            }
                        }
                        _ => {
                            return Err(Error::invalid(
                                "a FAB action declares exactly one of `target` or `action`",
                            ));
                        }
                    }
                    if action.files && action.action.is_none() {
                        return Err(Error::invalid(
                            "a FAB action with `files` needs a local `action`",
                        ));
                    }
                }
                fabs.push((slot.view.clone(), targets));
            } else {
                if !slot.actions.is_empty() || slot.view.is_some() {
                    return Err(Error::invalid(
                        "only `panel.fab` slots declare actions or a view",
                    ));
                }
                check_module(&slot.module)?;
                if !is_sha256(&slot.sha256) {
                    return Err(Error::invalid(
                        "the UI module `sha256` is not 64 lowercase hex",
                    ));
                }
                if is_modal {
                    if slot.parent.is_some() || slot.tab.is_some() {
                        return Err(Error::invalid(
                            "a `panel.modal` cannot be grouped or declare a tab label",
                        ));
                    }
                } else if slot.id == "panel.view" {
                    if let Some(parent) = slot.parent.as_deref() {
                        check_parent_reference(parent, &self.app.id)?;
                        if slot.tab.is_some() {
                            return Err(Error::invalid(
                                "a child slot uses `label` as its tab, not `tab`",
                            ));
                        }
                    }
                    if let Some(tab) = slot.tab.as_deref() {
                        check_tab_label(tab)?;
                    }
                } else if slot.parent.is_some() || slot.tab.is_some() {
                    return Err(Error::invalid(
                        "only `panel.view` slots can be grouped or declare a tab label",
                    ));
                }
            }
            if slot.id == "panel.view" {
                view_tags.insert(slot.tag.clone());
            }
            if is_modal {
                modal_tags.insert(slot.tag.clone());
            }
            let key = (slot.id.clone(), slot.tag.clone());
            if slots.contains(&key) {
                return Err(Error::invalid(format!(
                    "slot `{}` is contributed twice by `{}`",
                    slot.id, slot.tag
                )));
            }
            slots.push(key);
        }
        for (view, targets) in fabs {
            if let Some(view) = view {
                if !view_tags.contains(&view) {
                    return Err(Error::invalid(format!(
                        "FAB view `{view}` is not a `panel.view` of this app"
                    )));
                }
            }
            for target in targets {
                if !modal_tags.contains(&target) {
                    return Err(Error::invalid(format!(
                        "FAB target `{target}` is not a `panel.modal` of this app"
                    )));
                }
            }
        }

        let mut verbs = Vec::with_capacity(self.cli.len());
        for cli in &self.cli {
            let (id, _) = parse_call(&cli.call)?;
            if !exports.iter().any(|export| export == &id) {
                return Err(Error::invalid(format!(
                    "CLI verb `{}` calls `{}`, which the manifest does not export",
                    cli.verb, id
                )));
            }
            if !is_kebab(&cli.verb) {
                return Err(Error::invalid(format!(
                    "`{}` is not a valid CLI verb",
                    cli.verb
                )));
            }
            if verbs.contains(&cli.verb) {
                return Err(Error::invalid(format!(
                    "`{}` is declared twice as a CLI verb",
                    cli.verb
                )));
            }
            verbs.push(cli.verb.clone());
        }

        for (name, value) in [
            ("fuel", self.limits.fuel),
            ("memory-pages", self.limits.memory_pages.map(u64::from)),
            ("wall-ms", self.limits.wall_ms),
            ("bytes-total", self.limits.bytes_total),
            ("bytes-per-sec", self.limits.bytes_per_sec),
        ] {
            if value == Some(0) {
                return Err(Error::invalid(format!(
                    "`{name}` must be greater than zero"
                )));
            }
        }

        Ok(())
    }
}

/// `interface#function`, both validated.
/// Splits `interface#function`, validating both halves. Public because the API
/// surface must expose the same split the manifest validated.
pub fn parse_call(input: &str) -> Result<(String, String), Error> {
    let (interface, function) = input.split_once('#').ok_or_else(|| {
        Error::invalid(format!("`{input}` is not of the form interface#function"))
    })?;
    InterfaceId::parse(interface)?;
    if !is_kebab(function) {
        return Err(Error::invalid(format!(
            "`{function}` is not a valid function name"
        )));
    }
    Ok((interface.to_string(), function.to_string()))
}

/// A relative path inside the bundle.
fn check_service(service: &ServiceSection, version: u32) -> Result<(), Error> {
    let name = service.path.strip_prefix("bin/").ok_or_else(|| {
        Error::invalid(format!(
            "service path `{}` must be under `bin/`",
            service.path
        ))
    })?;
    if name.is_empty() || name.contains('/') || name == "." || name == ".." || name.starts_with('.')
    {
        return Err(Error::invalid(format!(
            "service path `{}` is not `bin/<file>`",
            service.path
        )));
    }
    if !is_sha256(&service.sha256) {
        return Err(Error::invalid(
            "the service binary `sha256` is not 64 lowercase hex",
        ));
    }
    if service.argv.is_empty() || service.argv.len() > 64 {
        return Err(Error::invalid(
            "service argv must have between 1 and 64 entries",
        ));
    }
    let declares_intent = !service.roots.is_empty()
        || !service.listen.is_empty()
        || !service.egress.is_empty()
        || service.uses_broker();
    if declares_intent && version < SERVICE_INTENT_MANIFEST_VERSION {
        return Err(Error::invalid(format!(
            "`roots`, `listen`, `egress` and `{{broker}}` need \
             `manifest_version = {SERVICE_INTENT_MANIFEST_VERSION}`"
        )));
    }
    if version >= SERVICE_INTENT_MANIFEST_VERSION {
        check_roots(&service.roots)?;
        check_listeners(&service.listen)?;
        check_egress(&service.egress)?;
    }
    let mut sockets = 0usize;
    let mut data = 0usize;
    let mut shared = 0usize;
    let mut brokers = 0usize;
    for arg in &service.argv {
        if arg.len() > 4096 {
            return Err(Error::invalid("a service argv entry is longer than 4 KiB"));
        }
        if arg.contains('\0') {
            return Err(Error::invalid("a service argv entry contains a NUL byte"));
        }
        if arg
            .split('/')
            .any(|segment| segment == "." || segment == "..")
        {
            return Err(Error::invalid(
                "a service argv entry may not contain `.` or `..` segments",
            ));
        }
        sockets += arg.matches("{socket}").count();
        data += arg.matches("{data}").count();
        shared += arg.matches("{shared}").count();
        brokers += arg.matches("{broker}").count();
        let rest = arg
            .replace("{socket}", "")
            .replace("{data}", "")
            .replace("{shared}", "")
            .replace("{broker}", "");
        if rest.contains('{') || rest.contains('}') {
            return Err(Error::invalid(
                "a service argv entry has an unknown placeholder",
            ));
        }
    }
    if sockets != 1 {
        return Err(Error::invalid(
            "service argv must contain exactly one `{socket}`",
        ));
    }
    if data > 1 {
        return Err(Error::invalid(
            "service argv may contain at most one `{data}`",
        ));
    }
    if shared > 1 {
        return Err(Error::invalid(
            "service argv may contain at most one `{shared}`",
        ));
    }
    if brokers > 1 {
        return Err(Error::invalid(
            "service argv may contain at most one `{broker}`",
        ));
    }
    Ok(())
}

/// The roots a service declares: absolute, no `.`/`..` components, `:ro` for a
/// read-only root, and never one of the implicit directories.
pub fn check_roots(roots: &[String]) -> Result<(), Error> {
    parse_roots(roots).map(|_| ())
}

/// One declared root, after validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub path: String,
    pub read_only: bool,
}

pub fn parse_roots(roots: &[String]) -> Result<Vec<Root>, Error> {
    let mut seen = HashSet::new();
    let mut parsed = Vec::with_capacity(roots.len());
    for root in roots {
        if root.len() > 4096 || root.contains('\0') {
            return Err(Error::invalid(format!(
                "root `{root}` is not a usable path"
            )));
        }
        let (path, read_only) = match root.rsplit_once(':') {
            Some((path, "ro")) => (path, true),
            Some(_) => {
                return Err(Error::invalid(format!(
                    "root `{root}` has an unknown mode; only `:ro` is accepted"
                )))
            }
            None => (root.as_str(), false),
        };
        if matches!(path, "{data}" | "{shared}" | "{socket}" | "{broker}") {
            return Err(Error::invalid(format!(
                "`{path}` is implicit and cannot be declared as a root"
            )));
        }
        if !path.starts_with('/') {
            return Err(Error::invalid(format!(
                "root `{path}` is not an absolute path"
            )));
        }
        let canonical = path == "/"
            || path
                .split('/')
                .skip(1)
                .all(|segment| !segment.is_empty() && segment != "." && segment != "..");
        if path.contains('\\') || !canonical {
            return Err(Error::invalid(format!(
                "root `{path}` is not a canonical absolute path"
            )));
        }
        if !seen.insert(path.to_string()) {
            return Err(Error::invalid(format!("root `{root}` is declared twice")));
        }
        parsed.push(Root {
            path: path.to_string(),
            read_only,
        });
    }
    Ok(parsed)
}

/// A listener the service intends to bind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listener {
    Tcp {
        ip: Option<std::net::IpAddr>,
        port: u16,
    },
    Udp {
        port: u16,
    },
}

impl Listener {
    /// A port the kernel only lets a privileged process bind.
    pub const fn is_privileged(self) -> bool {
        self.port() < 1024
    }

    pub const fn port(self) -> u16 {
        match self {
            Self::Tcp { port, .. } | Self::Udp { port } => port,
        }
    }
}

pub fn check_listeners(listen: &[String]) -> Result<(), Error> {
    parse_listeners(listen).map(|_| ())
}

pub fn parse_listeners(listen: &[String]) -> Result<Vec<Listener>, Error> {
    let mut seen = HashSet::new();
    let mut parsed = Vec::with_capacity(listen.len());
    for listener in listen {
        if !seen.insert(listener.clone()) {
            return Err(Error::invalid(format!(
                "listener `{listener}` is declared twice"
            )));
        }
        let rest = listener
            .strip_prefix("tcp:")
            .or_else(|| listener.strip_prefix("udp:"))
            .ok_or_else(|| {
                Error::invalid(format!("listener `{listener}` is not `tcp:` or `udp:`"))
            })?;
        let tcp = listener.starts_with("tcp:");
        let (ip, port) = if let Some(after) = rest.strip_prefix('[') {
            if !tcp {
                return Err(Error::invalid(format!(
                    "listener `{listener}`: `udp:` takes a port, not an address"
                )));
            }
            let (ip, port) = after.split_once("]:").ok_or_else(|| {
                Error::invalid(format!(
                    "listener `{listener}` has an unclosed IPv6 address"
                ))
            })?;
            check_ip(ip, listener)?;
            (Some(ip.parse().expect("validated IP")), port)
        } else if let Some((host, port)) = rest.rsplit_once(':') {
            if !tcp {
                return Err(Error::invalid(format!(
                    "listener `{listener}`: `udp:` takes a port, not an address"
                )));
            }
            check_ip(host, listener)?;
            (Some(host.parse().expect("validated IP")), port)
        } else {
            (None, rest)
        };
        check_port(port, listener)?;
        let port: u16 = port.parse().expect("validated port");
        parsed.push(if tcp {
            Listener::Tcp { ip, port }
        } else {
            Listener::Udp { port }
        });
    }
    Ok(parsed)
}

/// `any`, or `host:port` / `cidr:port` entries. Intent until L2.
fn check_egress(egress: &[String]) -> Result<(), Error> {
    if egress.iter().any(|entry| entry == "any") {
        if egress.len() != 1 {
            return Err(Error::invalid(
                "`egress = [\"any\"]` cannot be combined with other entries",
            ));
        }
        return Ok(());
    }
    let mut seen = HashSet::new();
    for entry in egress {
        if !seen.insert(entry.clone()) {
            return Err(Error::invalid(format!(
                "egress `{entry}` is declared twice"
            )));
        }
        if entry.contains("://") || entry.contains('*') || entry.contains(' ') {
            return Err(Error::invalid(format!(
                "egress `{entry}` is not a host or cidr with a port"
            )));
        }
        let (host, port) = entry
            .rsplit_once(':')
            .ok_or_else(|| Error::invalid(format!("egress `{entry}` has no port")))?;
        check_port(port, entry)?;
        if host.is_empty() {
            return Err(Error::invalid(format!("egress `{entry}` has no host")));
        }
        let bare = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .unwrap_or(host);
        if let Some((ip, prefix)) = bare.split_once('/') {
            if !is_ipv4(ip) {
                return Err(Error::invalid(format!(
                    "egress `{entry}` supports IPv4 CIDR only; use a bracketed IPv6 host"
                )));
            }
            let prefix: u8 = prefix
                .parse()
                .map_err(|_| Error::invalid(format!("egress `{entry}` has a bad prefix")))?;
            if prefix > 32 {
                return Err(Error::invalid(format!(
                    "egress `{entry}` has a prefix out of range"
                )));
            }
        } else if !is_ip(bare) && !is_hostname(bare) {
            return Err(Error::invalid(format!(
                "egress `{entry}` has an invalid host"
            )));
        }
    }
    Ok(())
}

/// Re-checks the frozen service intent of a grant. The grant freezes what the
/// operator approved; this refuses a document that could not be approved today.
pub fn validate_service_intent(
    roots: &[String],
    listen: &[String],
    egress: &[String],
) -> Result<(), Error> {
    check_roots(roots)?;
    check_listeners(listen)?;
    check_egress(egress)
}

fn check_ip(host: &str, entry: &str) -> Result<(), Error> {
    if !is_ip(host) {
        return Err(Error::invalid(format!(
            "`{entry}` does not contain a valid IP address"
        )));
    }
    Ok(())
}

fn is_ip(host: &str) -> bool {
    host.parse::<std::net::IpAddr>().is_ok()
}

fn is_ipv4(host: &str) -> bool {
    host.parse::<std::net::Ipv4Addr>().is_ok()
}

fn is_hostname(host: &str) -> bool {
    host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

fn check_port(port: &str, entry: &str) -> Result<(), Error> {
    if port.is_empty()
        || !port.bytes().all(|byte| byte.is_ascii_digit())
        || (port.len() > 1 && port.starts_with('0'))
    {
        return Err(Error::invalid(format!(
            "`{entry}` does not have a canonical port"
        )));
    }
    let value: u16 = port
        .parse()
        .map_err(|_| Error::invalid(format!("`{entry}` has a bad port")))?;
    if value == 0 {
        return Err(Error::invalid(format!(
            "`{entry}` has port 0; ports are 1-65535"
        )));
    }
    Ok(())
}

fn check_relative(path: &str, what: &str) -> Result<(), Error> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(Error::invalid(format!(
            "the {what} `{path}` is not a relative path inside the bundle"
        )));
    }
    Ok(())
}

/// A route path: leading slash, no empty or dot segments, and not `assets`.
fn check_route_path(path: &str) -> Result<(), Error> {
    let rest = path
        .strip_prefix('/')
        .ok_or_else(|| Error::invalid(format!("route path `{path}` must start with `/`")))?;
    if rest.is_empty() {
        return Err(Error::invalid("a route path cannot be the empty root"));
    }
    if rest
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(Error::invalid(format!(
            "route path `{path}` has an empty or relative segment"
        )));
    }
    if rest == "assets" || rest.starts_with("assets/") {
        return Err(Error::invalid(format!(
            "route path `{path}` uses `assets`, which is reserved for UI modules"
        )));
    }
    Ok(())
}

/// An icon is either a name from the panel's vocabulary or an asset path with
/// a pinned hash. Names never contain `/`; assets never carry a bare name.
fn check_icon(icon: Option<&str>, hash: Option<&str>, what: &str) -> Result<(), Error> {
    match (icon, hash) {
        (None, None) => Ok(()),
        (None, Some(_)) => Err(Error::invalid(format!("{what} hash requires an icon"))),
        (Some(name), None) => {
            if !is_kebab(name) {
                return Err(Error::invalid(format!(
                    "{what} `{name}` is not a name or an asset with a hash"
                )));
            }
            Ok(())
        }
        (Some(asset), Some(hash)) => {
            check_relative(asset, "icon asset")?;
            if !asset.starts_with("web/") {
                return Err(Error::invalid(format!(
                    "the icon asset `{asset}` must live under `web/`"
                )));
            }
            if !(asset.ends_with(".svg") || asset.ends_with(".png") || asset.ends_with(".webp")) {
                return Err(Error::invalid(format!(
                    "the icon asset `{asset}` is not a .svg, .png or .webp file"
                )));
            }
            if !is_sha256(hash) {
                return Err(Error::invalid(
                    "the icon asset `sha256` is not 64 lowercase hex",
                ));
            }
            Ok(())
        }
    }
}

/// A UI module path. Only files a browser can load.
fn check_module(module: &str) -> Result<(), Error> {
    check_relative(module, "UI module")?;
    if !(module.ends_with(".js") || module.ends_with(".mjs") || module.ends_with(".css")) {
        return Err(Error::invalid(format!(
            "the UI module `{module}` is not a .js, .mjs or .css file"
        )));
    }
    Ok(())
}

/// The declarative UI contract (§32): schema 1, one XML document and optional
/// per-component wasm modules, all under `ui/` and hash-pinned.
fn check_ui(ui: &UiSection) -> Result<(), Error> {
    if ui.schema != 1 {
        return Err(Error::invalid(format!(
            "the UI schema {} is not supported; this engine speaks 1",
            ui.schema
        )));
    }
    check_ui_asset(&ui.source, "UI document", ".xml")?;
    if !is_sha256(&ui.sha256) {
        return Err(Error::invalid(
            "the UI document `sha256` is not 64 lowercase hex",
        ));
    }
    let mut components = std::collections::BTreeSet::new();
    let mut sources = std::collections::BTreeSet::new();
    sources.insert(ui.source.as_str());
    for behavior in &ui.behavior {
        if !is_kebab(&behavior.component) {
            return Err(Error::invalid(format!(
                "`{}` is not a valid UI component name",
                behavior.component
            )));
        }
        if !components.insert(behavior.component.as_str()) {
            return Err(Error::invalid(format!(
                "the UI component `{}` has two behaviour modules",
                behavior.component
            )));
        }
        check_ui_asset(&behavior.source, "UI behaviour", ".wasm")?;
        if !sources.insert(behavior.source.as_str()) {
            return Err(Error::invalid(format!(
                "the UI asset `{}` is declared twice",
                behavior.source
            )));
        }
        if !is_sha256(&behavior.sha256) {
            return Err(Error::invalid(format!(
                "the UI behaviour `{}` has no 64 lowercase hex sha256",
                behavior.component
            )));
        }
    }
    Ok(())
}

fn check_ui_asset(path: &str, what: &str, extension: &str) -> Result<(), Error> {
    check_relative(path, what)?;
    if !path.starts_with("ui/") {
        return Err(Error::invalid(format!(
            "the {what} `{path}` must live under `ui/`"
        )));
    }
    if !path.ends_with(extension) {
        return Err(Error::invalid(format!(
            "the {what} `{path}` is not a {extension} file"
        )));
    }
    Ok(())
}

/// Slot ids are dotted and lowercase: `panel.view`, `panel.nav.secondary`.
fn is_slot_id(input: &str) -> bool {
    !input.is_empty()
        && input.len() <= 64
        && input.split('.').all(is_kebab)
        && !input.contains("..")
}

/// A parent is `<app-id>#<slot-tag>`: the tag is what identifies one view of
/// an app that contributes several.
fn check_parent_reference(parent: &str, own_app: &str) -> Result<(), Error> {
    let (app, tag) = parent
        .split_once('#')
        .ok_or_else(|| Error::invalid("a slot `parent` must be `<app-id>#<slot-tag>`"))?;
    if app == own_app {
        return Err(Error::invalid(
            "a view slot cannot name its own app as parent",
        ));
    }
    AppId::parse(app)?;
    if !is_kebab(tag) {
        return Err(Error::invalid(format!(
            "`{tag}` is not a valid parent slot tag"
        )));
    }
    Ok(())
}

/// A FAB action label is display text, not an id.
fn check_action_label(label: &str) -> Result<(), Error> {
    if label.trim().is_empty() || label.chars().count() > 64 || label.chars().any(char::is_control)
    {
        return Err(Error::invalid(
            "a FAB action label must be 1-64 printable characters",
        ));
    }
    Ok(())
}

/// A sub-tab label is text, not an id: keep it short and printable.
fn check_tab_label(label: &str) -> Result<(), Error> {
    if label.trim().is_empty() || label.chars().count() > 64 || label.chars().any(char::is_control)
    {
        return Err(Error::invalid(
            "a slot `tab` must be 1-64 printable characters",
        ));
    }
    Ok(())
}

#[cfg(all(test, feature = "parse"))]
mod tests {
    use super::*;

    const VALID: &str = r#"
manifest_version = 2

[app]
id = "org.example.notes"
alias = "notes"
namespace = "example:notes"
name = "Notes"
version = "0.1.0"

[wasm]
path = "wasm/notes.wasm"
sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

[[export]]
interface = "example:notes/list@1.0.0"

[[import]]
interface = "anth:store/kv@1.0.0"

[[route]]
method = "GET"
path = "/notes"
call = "example:notes/list@1.0.0#all"

[[slot]]
id = "panel.view"
label = "Notes"
icon = "notes"
order = 10
hidden = true
tag = "anth-notes"
module = "web/notes.js"
sha256 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"

[[cli]]
call = "example:notes/list@1.0.0#all"
verb = "list"

[limits]
fuel = 10_000_000
memory-pages = 256
wall-ms = 5000
"#;

    fn valid() -> Manifest {
        Manifest::parse(VALID).expect("parse")
    }

    const SERVICE: &str = r#"
manifest_version = 3

[app]
id = "org.example.notes"
alias = "notes"
namespace = "example:notes"
name = "Notes"
version = "0.1.0"

[service]
path = "bin/notes"
sha256 = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
class = "host"
argv = ["--socket", "{socket}"]

[[export]]
interface = "example:notes/list@1.0.0"

[[export]]
interface = "example:notes/view@1.0.0"

[[route]]
method = "GET"
path = "/notes"
call = "example:notes/list@1.0.0#all"

[[cli]]
call = "example:notes/list@1.0.0#all"
verb = "list"
"#;

    const HYBRID: &str = r#"
manifest_version = 3

[app]
id = "org.example.notes"
namespace = "example:notes"
name = "Notes"
version = "0.1.0"

[wasm]
path = "wasm/notes.wasm"
sha256 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

[service]
path = "bin/notes"
sha256 = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
class = "socket"
argv = ["--socket", "{socket}"]

[[export]]
interface = "example:notes/list@1.0.0"
target = "service"

[[export]]
interface = "example:notes/view@1.0.0"
target = "wasm"
"#;

    #[test]
    fn icons_are_names_or_pinned_assets() {
        let mut manifest = valid();
        manifest.app.icon = Some("notes".to_string());
        manifest.validate().expect("icon name");

        let mut manifest = valid();
        manifest.app.icon = Some("web/icon.svg".to_string());
        manifest.app.icon_sha256 = Some("d".repeat(64));
        manifest.validate().expect("icon asset");

        let mut manifest = valid();
        manifest.app.icon = Some("web/icon.svg".to_string());
        let error = manifest.validate().expect_err("asset without hash");
        assert!(error.message().contains("not a name"), "{error}");

        let mut manifest = valid();
        manifest.app.icon_sha256 = Some("d".repeat(64));
        assert!(manifest.validate().is_err());

        let mut manifest = valid();
        manifest.slot[0].icon = Some("web/icon.svg".to_string());
        assert!(manifest.validate().is_err());

        let mut manifest = valid();
        manifest.slot[0].icon = Some("web/icon.svg".to_string());
        manifest.slot[0].icon_sha256 = Some("e".repeat(64));
        manifest.validate().expect("slot icon asset");
    }

    #[test]
    fn a_complete_manifest_validates() {
        let manifest = valid();
        manifest.validate().expect("validate");
        assert_eq!(manifest.app.id, "org.example.notes");
        assert_eq!(manifest.slot[0].order, 10);
        assert!(manifest.slot[0].hidden);
    }

    #[test]
    fn a_view_slot_can_be_grouped_and_label_its_tab() {
        let mut manifest = valid();
        manifest.slot[0].parent = Some("org.example.parent#notes".to_string());
        manifest.validate().expect("parent");

        let mut manifest = valid();
        manifest.slot[0].tab = Some("Overview".to_string());
        manifest.validate().expect("tab label");

        let mut manifest = valid();
        manifest.slot[0].parent = Some("org.example.notes#notes".to_string());
        let error = manifest.validate().expect_err("self parent");
        assert!(error.message().contains("own app"), "{error}");

        let mut manifest = valid();
        manifest.slot[0].parent = Some("not-an-app#view".to_string());
        assert!(manifest.validate().is_err());

        let mut manifest = valid();
        manifest.slot[0].parent = Some("org.example.parent#notes".to_string());
        manifest.slot[0].tab = Some("Child tab".to_string());
        let error = manifest.validate().expect_err("child tab");
        assert!(error.message().contains("`label`"), "{error}");

        let mut manifest = valid();
        manifest.slot[0].tab = Some("  ".to_string());
        assert!(manifest.validate().is_err());

        let mut manifest = valid();
        manifest.slot[0].tab = Some("ñ".repeat(64));
        manifest.validate().expect("64 characters");
        manifest.slot[0].tab = Some("ñ".repeat(65));
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn a_parent_needs_an_app_and_a_slot_tag() {
        for parent in ["org.example.parent", "org.example.parent#not a tag"] {
            let mut manifest = valid();
            manifest.slot[0].parent = Some(parent.to_string());
            assert!(manifest.validate().is_err(), "{parent}");
        }
    }

    #[test]
    fn only_view_slots_can_be_grouped() {
        let mut manifest = valid();
        manifest.slot[0].id = "panel.action".to_string();
        manifest.slot[0].parent = Some("org.example.parent#notes".to_string());
        let error = manifest.validate().expect_err("action slot");
        assert!(error.message().contains("panel.view"), "{error}");
    }

    fn extra_slot(id: &str, tag: &str, module: &str, sha256: &str) -> SlotSection {
        SlotSection {
            id: id.to_string(),
            label: tag.to_string(),
            icon: None,
            icon_sha256: None,
            order: 10,
            hidden: false,
            parent: None,
            tab: None,
            view: None,
            actions: Vec::new(),
            tag: tag.to_string(),
            module: module.to_string(),
            sha256: sha256.to_string(),
        }
    }

    fn modal_slot() -> SlotSection {
        extra_slot(
            "panel.modal",
            "edit-note",
            "web/edit-note.js",
            &"c".repeat(64),
        )
    }

    fn fab_slot(actions: Vec<FabAction>) -> SlotSection {
        let mut fab = extra_slot("panel.fab", "note-actions", "", "");
        fab.label = "Add".to_string();
        fab.view = Some("anth-notes".to_string());
        fab.actions = actions;
        fab
    }

    fn fab_action(label: &str, tag: &str) -> FabAction {
        FabAction {
            label: label.to_string(),
            icon: None,
            icon_sha256: None,
            tag: tag.to_string(),
            target: None,
            action: None,
            files: false,
        }
    }

    #[test]
    fn a_fab_opens_a_modal_or_sends_a_local_action() {
        let mut manifest = valid();
        manifest.slot.push(modal_slot());
        let mut open = fab_action("Edit", "edit");
        open.target = Some("edit-note".to_string());
        let mut refresh = fab_action("Refresh", "refresh");
        refresh.action = Some("refresh".to_string());
        manifest.slot.push(fab_slot(vec![open, refresh]));
        manifest.validate().expect("fab");
    }

    #[test]
    fn a_fab_action_declares_exactly_one_destination() {
        for (target, action, expected) in [
            (None, None, "exactly one"),
            (Some("edit-note"), Some("refresh"), "exactly one"),
        ] {
            let mut manifest = valid();
            manifest.slot.push(modal_slot());
            let mut candidate = fab_action("Edit", "edit");
            candidate.target = target.map(str::to_string);
            candidate.action = action.map(str::to_string);
            manifest.slot.push(fab_slot(vec![candidate]));
            let error = manifest.validate().expect_err("destination");
            assert!(error.message().contains(expected), "{error}");
        }
    }

    #[test]
    fn a_fab_targets_a_modal_of_its_own_app() {
        let mut manifest = valid();
        let mut open = fab_action("Edit", "edit");
        open.target = Some("edit-note".to_string());
        manifest.slot.push(fab_slot(vec![open]));
        let error = manifest.validate().expect_err("missing modal");
        assert!(error.message().contains("panel.modal"), "{error}");
    }

    #[test]
    fn a_fab_view_must_exist_in_the_same_app() {
        let mut manifest = valid();
        let mut fab = fab_slot(Vec::new());
        fab.view = Some("missing".to_string());
        fab.actions = vec![fab_action("Refresh", "refresh")];
        fab.actions[0].action = Some("refresh".to_string());
        manifest.slot.push(fab);
        let error = manifest.validate().expect_err("missing view");
        assert!(error.message().contains("panel.view"), "{error}");
    }

    #[test]
    fn a_fab_is_declarative_and_a_modal_is_a_module() {
        let mut manifest = valid();
        let mut fab = fab_slot(Vec::new());
        fab.actions = vec![fab_action("Refresh", "refresh")];
        fab.actions[0].action = Some("refresh".to_string());
        fab.module = "web/fab.js".to_string();
        manifest.slot.push(fab);
        let error = manifest.validate().expect_err("fab module");
        assert!(error.message().contains("declarative"), "{error}");

        let mut manifest = valid();
        let mut modal = modal_slot();
        modal.module = String::new();
        manifest.slot.push(modal);
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn a_fab_needs_at_least_one_action_and_unique_tags() {
        let mut manifest = valid();
        manifest.slot.push(fab_slot(Vec::new()));
        let error = manifest.validate().expect_err("empty fab");
        assert!(error.message().contains("at least one action"), "{error}");

        let mut manifest = valid();
        let mut first = fab_action("First", "same");
        first.action = Some("refresh".to_string());
        let mut second = fab_action("Second", "same");
        second.action = Some("refresh".to_string());
        manifest.slot.push(fab_slot(vec![first, second]));
        let error = manifest.validate().expect_err("duplicate action");
        assert!(error.message().contains("declared twice"), "{error}");
    }

    #[test]
    fn only_fabs_declare_actions_or_a_view() {
        let mut manifest = valid();
        manifest.slot[0].view = Some("anth-notes".to_string());
        let error = manifest.validate().expect_err("view on a view");
        assert!(error.message().contains("only `panel.fab`"), "{error}");

        let mut manifest = valid();
        manifest.slot[0].actions = vec![fab_action("Refresh", "refresh")];
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn a_fab_action_label_is_display_text() {
        let mut manifest = valid();
        let mut action = fab_action("", "refresh");
        action.action = Some("refresh".to_string());
        manifest.slot.push(fab_slot(vec![action]));
        assert!(manifest.validate().is_err());

        let mut manifest = valid();
        let mut action = fab_action(&"ñ".repeat(65), "refresh");
        action.action = Some("refresh".to_string());
        manifest.slot.push(fab_slot(vec![action]));
        assert!(manifest.validate().is_err());
    }

    #[test]
    fn a_file_picker_action_needs_a_local_action() {
        let mut manifest = valid();
        let mut action = fab_action("Upload", "upload");
        action.action = Some("upload".to_string());
        action.files = true;
        manifest.slot.push(fab_slot(vec![action]));
        manifest.validate().expect("file picker");

        let mut manifest = valid();
        manifest.slot.push(modal_slot());
        let mut action = fab_action("Pick", "pick");
        action.target = Some("edit-note".to_string());
        action.files = true;
        manifest.slot.push(fab_slot(vec![action]));
        let error = manifest.validate().expect_err("target with files");
        assert!(error.message().contains("local `action`"), "{error}");
    }

    #[test]
    fn a_multi_action_fab_needs_a_trigger_label() {
        let first = {
            let mut action = fab_action("First", "first");
            action.action = Some("refresh".to_string());
            action
        };
        let second = {
            let mut action = fab_action("Second", "second");
            action.action = Some("refresh".to_string());
            action
        };
        let mut manifest = valid();
        let mut fab = fab_slot(vec![first.clone(), second]);
        fab.label = String::new();
        manifest.slot.push(fab);
        assert!(manifest.validate().is_err());

        // A single-action FAB uses the action label, so its own label is unused.
        let mut manifest = valid();
        let mut fab = fab_slot(vec![first]);
        fab.label = String::new();
        manifest.slot.push(fab);
        manifest.validate().expect("single action");
    }

    #[test]
    fn unknown_keys_are_refused() {
        let text = VALID.replace("name = \"Notes\"", "name = \"Notes\"\nnmae = \"typo\"");
        let error = Manifest::parse(&text).expect_err("unknown key");
        assert!(error.message().contains("nmae"), "{error}");
    }

    #[test]
    fn an_export_must_live_under_the_app_namespace() {
        let mut manifest = valid();
        manifest.export[0].interface = "other:notes/list@1.0.0".to_string();
        let error = manifest.validate().expect_err("namespace");
        assert!(error.message().contains("does not live under"), "{error}");
    }

    #[test]
    fn an_app_cannot_export_a_native_interface() {
        let mut manifest = valid();
        manifest.export[0].interface = "anth:env/info@1.0.0".to_string();
        manifest.route.clear();
        manifest.cli.clear();
        let error = manifest.validate().expect_err("native export");
        assert!(error.message().contains("native set"), "{error}");
    }

    #[test]
    fn an_app_cannot_use_the_engine_namespace() {
        let mut manifest = valid();
        manifest.app.namespace = "anth:tools".to_string();
        manifest.export[0].interface = "anth:tools/list@1.0.0".to_string();
        manifest.route[0].call = "anth:tools/list@1.0.0#all".to_string();
        manifest.cli[0].call = "anth:tools/list@1.0.0#all".to_string();
        let error = manifest.validate().expect_err("namespace");
        assert!(error.message().contains("owns its own"), "{error}");
    }

    #[test]
    fn an_export_needs_a_component() {
        let mut manifest = valid();
        manifest.wasm = None;
        let error = manifest.validate().expect_err("wasm");
        assert!(error.message().contains("needs a `[wasm]`"), "{error}");
    }

    #[test]
    fn a_service_manifest_validates() {
        let manifest = Manifest::parse(SERVICE).expect("parse");
        manifest.validate().expect("validate");
        assert_eq!(manifest.export.len(), 2);
        assert_eq!(manifest.service_risk(), Risk::Host);
        assert_eq!(
            manifest.interface_target("example:notes/list@1.0.0"),
            Some(ExportTarget::Service)
        );
        assert_eq!(
            manifest.interface_target("example:notes/view@1.0.0"),
            Some(ExportTarget::Service)
        );
        assert_eq!(manifest.interface_target("example:other@1.0.0"), None);
    }

    #[test]
    fn a_hybrid_manifest_validates() {
        let manifest = Manifest::parse(HYBRID).expect("parse");
        manifest.validate().expect("validate");
        assert_eq!(manifest.service_risk(), Risk::Admin);
        assert_eq!(
            manifest.interface_target("example:notes/list@1.0.0"),
            Some(ExportTarget::Service)
        );
        assert_eq!(
            manifest.interface_target("example:notes/view@1.0.0"),
            Some(ExportTarget::Wasm)
        );
    }

    #[test]
    fn a_v3_app_needs_a_half() {
        let text = SERVICE
            .split("[service]")
            .next()
            .expect("prefix")
            .to_string();
        let manifest = Manifest::parse(&text).expect("parse");
        let error = manifest.validate().expect_err("no half");
        assert!(error.message().contains("`[service]`"), "{error}");
    }

    #[test]
    fn v2_cannot_declare_a_service() {
        let mut manifest = Manifest::parse(SERVICE).expect("parse");
        manifest.manifest_version = MANIFEST_VERSION;
        let error = manifest.validate().expect_err("v2 service");
        assert!(error.message().contains("manifest_version = 3"), "{error}");
    }

    #[test]
    fn a_service_needs_an_export() {
        let mut manifest = Manifest::parse(SERVICE).expect("parse");
        manifest.export.clear();
        let error = manifest.validate().expect_err("no export");
        assert!(
            error
                .message()
                .contains("at least one service `[[export]]`"),
            "{error}"
        );
    }

    #[test]
    fn a_hybrid_export_must_declare_its_target() {
        let mut manifest = Manifest::parse(HYBRID).expect("parse");
        manifest.export[0].target = None;
        let error = manifest.validate().expect_err("ambiguous target");
        assert!(error.message().contains("must declare `target"), "{error}");
    }

    #[test]
    fn a_service_export_needs_a_service_section() {
        let mut manifest = valid();
        manifest.manifest_version = SERVICE_MANIFEST_VERSION;
        manifest.export[0].target = Some(ExportTarget::Service);
        let error = manifest.validate().expect_err("no service");
        assert!(error.message().contains("no `[service]`"), "{error}");
    }

    #[test]
    fn a_service_path_is_bin_file() {
        for path in ["apps/fs", "bin/../fs", "bin/dir/fs", "bin/.fs", "fs"] {
            let mut manifest = Manifest::parse(SERVICE).expect("parse");
            manifest.service.as_mut().expect("service").path = path.to_string();
            let error = manifest.validate().expect_err(path);
            assert!(error.message().contains("bin/"), "{path}: {error}");
        }
    }

    #[test]
    fn a_service_argv_may_name_one_data_directory() {
        let mut manifest = Manifest::parse(SERVICE).expect("parse");
        manifest.service.as_mut().expect("service").argv = vec![
            "--socket".to_string(),
            "{socket}".to_string(),
            "--state".to_string(),
            "{data}/state.json".to_string(),
        ];
        manifest.validate().expect("data dir");

        manifest.service.as_mut().expect("service").argv = vec![
            "--socket".to_string(),
            "{socket}".to_string(),
            "{data}".to_string(),
            "{data}".to_string(),
        ];
        let error = manifest.validate().expect_err("two data dirs");
        assert!(error.message().contains("at most one `{data}`"), "{error}");
    }

    #[test]
    fn a_service_argv_may_name_the_engine_shared_state_once() {
        let mut manifest = Manifest::parse(SERVICE).expect("parse");
        manifest.service.as_mut().expect("service").argv = vec![
            "--socket".to_string(),
            "{socket}".to_string(),
            "--state".to_string(),
            "{shared}/emulator/host.json".to_string(),
        ];
        manifest.validate().expect("shared state");

        manifest.service.as_mut().expect("service").argv = vec![
            "--socket".to_string(),
            "{socket}".to_string(),
            "{shared}".to_string(),
            "{shared}".to_string(),
        ];
        let error = manifest.validate().expect_err("two shared dirs");
        assert!(
            error.message().contains("at most one `{shared}`"),
            "{error}"
        );
    }

    #[test]
    fn a_service_argv_may_not_traverse_with_dots() {
        for argv in [
            vec![
                "--socket".to_string(),
                "{socket}".to_string(),
                "{shared}/../x".to_string(),
            ],
            vec![
                "--socket".to_string(),
                "{socket}".to_string(),
                "./bin".to_string(),
            ],
        ] {
            let mut manifest = Manifest::parse(SERVICE).expect("parse");
            manifest.service.as_mut().expect("service").argv = argv.clone();
            let error = manifest.validate().expect_err("traversal");
            assert!(error.message().contains("`..`"), "{argv:?}: {error}");
        }
    }

    #[test]
    fn a_service_argv_needs_exactly_one_socket() {
        for argv in [
            vec!["--serve".to_string()],
            vec![
                "--socket".to_string(),
                "{socket}".to_string(),
                "{socket}".to_string(),
            ],
            vec!["--socket".to_string(), "{root}".to_string()],
        ] {
            let mut manifest = Manifest::parse(SERVICE).expect("parse");
            manifest.service.as_mut().expect("service").argv = argv.clone();
            let error = manifest.validate().expect_err("argv");
            assert!(
                error.message().contains("{socket}") || error.message().contains("placeholder"),
                "{argv:?}: {error}"
            );
        }
    }

    #[test]
    fn a_service_argv_is_bounded() {
        let mut manifest = Manifest::parse(SERVICE).expect("parse");
        let service = manifest.service.as_mut().expect("service");
        service.argv = (0..65).map(|index| format!("--{index}")).collect();
        let error = manifest.validate().expect_err("argv length");
        assert!(error.message().contains("64"), "{error}");

        let mut manifest = Manifest::parse(SERVICE).expect("parse");
        let service = manifest.service.as_mut().expect("service");
        service.argv = vec!["x".repeat(4097), "{socket}".to_string()];
        let error = manifest.validate().expect_err("argv entry");
        assert!(error.message().contains("4 KiB"), "{error}");
    }

    #[test]
    fn a_service_binary_is_hashed() {
        let mut manifest = Manifest::parse(SERVICE).expect("parse");
        manifest.service.as_mut().expect("service").sha256 = "not-a-hash".to_string();
        let error = manifest.validate().expect_err("hash");
        assert!(error.message().contains("sha256"), "{error}");
    }

    #[test]
    fn a_route_can_opt_into_streaming() {
        let text = VALID.replace(
            "path = \"/notes\"\ncall = \"example:notes/list@1.0.0#all\"",
            "path = \"/notes\"\ncall = \"example:notes/list@1.0.0#all\"\nstream = true",
        );
        let manifest = Manifest::parse(&text).expect("parse");
        assert!(manifest.route[0].stream);
        manifest.validate().expect("validate");
    }

    #[test]
    fn routes_are_buffered_unless_they_opt_in() {
        let manifest = valid();
        assert!(!manifest.route[0].stream);
    }

    #[test]
    fn a_stream_route_cannot_answer_head() {
        let mut manifest = valid();
        manifest.route[0].stream = true;
        manifest.route[0].method = "HEAD".to_string();
        let error = manifest.validate().expect_err("head stream");
        assert!(error.message().contains("cannot answer HEAD"), "{error}");
    }

    #[test]
    fn a_websocket_route_is_a_stream_get_with_an_optional_write() {
        let text = VALID.replace(
            "path = \"/notes\"\ncall = \"example:notes/list@1.0.0#all\"",
            "path = \"/notes\"\ncall = \"example:notes/list@1.0.0#all\"\nstream = true\ntransport = \"websocket\"",
        );
        let manifest = Manifest::parse(&text).expect("parse");
        assert_eq!(manifest.route[0].transport, RouteTransport::Websocket);

        let mut manifest = manifest;
        manifest.route[0].write = Some("example:notes/list@1.0.0#all".to_string());
        manifest.validate().expect("write");

        let mut manifest = valid();
        manifest.route[0].stream = true;
        manifest.route[0].transport = RouteTransport::Websocket;
        manifest.route[0].write = Some("example:other/list@1.0.0#all".to_string());
        let error = manifest.validate().expect_err("unexported write");
        assert!(error.message().contains("does not export"), "{error}");
    }

    #[test]
    fn a_websocket_route_needs_stream_and_get() {
        let mut manifest = valid();
        manifest.route[0].transport = RouteTransport::Websocket;
        let error = manifest.validate().expect_err("no stream");
        assert!(error.message().contains("must also be"), "{error}");

        let mut manifest = valid();
        manifest.route[0].stream = true;
        manifest.route[0].transport = RouteTransport::Websocket;
        manifest.route[0].method = "POST".to_string();
        let error = manifest.validate().expect_err("not get");
        assert!(error.message().contains("must use GET"), "{error}");
    }

    #[test]
    fn a_write_call_needs_a_websocket_route() {
        let mut manifest = valid();
        manifest.route[0].write = Some("example:notes/list@1.0.0#all".to_string());
        let error = manifest.validate().expect_err("no websocket");
        assert!(error.message().contains("not a WebSocket"), "{error}");
    }

    #[test]
    fn an_events_route_is_an_http_stream() {
        let mut manifest = valid();
        manifest.route[0].stream = true;
        manifest.route[0].events = true;
        manifest.validate().expect("events");

        manifest.route[0].stream = false;
        let error = manifest.validate().expect_err("events without stream");
        assert!(error.message().contains("must also be"), "{error}");

        let mut manifest = valid();
        manifest.route[0].stream = true;
        manifest.route[0].events = true;
        manifest.route[0].transport = RouteTransport::Websocket;
        let error = manifest.validate().expect_err("events on ws");
        assert!(error.message().contains("HTTP only"), "{error}");
    }

    #[test]
    fn two_routes_cannot_share_a_method_and_path() {
        let mut manifest = valid();
        let mut second = manifest.route[0].clone();
        second.call = "example:notes/list@1.0.0#all".to_string();
        manifest.route.push(second);
        let error = manifest.validate().expect_err("duplicate route");
        assert!(error.message().contains("declared twice"), "{error}");
    }

    #[test]
    fn assets_is_reserved_for_ui_modules() {
        let mut manifest = valid();
        manifest.route[0].path = "/assets/x".to_string();
        let error = manifest.validate().expect_err("reserved");
        assert!(error.message().contains("reserved"), "{error}");
    }

    #[test]
    fn a_route_must_use_a_declared_method() {
        let mut manifest = valid();
        manifest.route[0].method = "OPTIONS".to_string();
        let error = manifest.validate().expect_err("method");
        assert!(error.message().contains("not a route method"), "{error}");
    }

    #[test]
    fn a_reserved_alias_is_refused() {
        let mut manifest = valid();
        manifest.app.alias = Some("install".to_string());
        let error = manifest.validate().expect_err("reserved");
        assert!(error.message().contains("reserved"), "{error}");
    }

    #[test]
    fn a_duplicate_verb_is_refused() {
        let mut manifest = valid();
        let second = manifest.cli[0].clone();
        manifest.cli.push(second);
        let error = manifest.validate().expect_err("duplicate verb");
        assert!(error.message().contains("twice"), "{error}");
    }

    #[test]
    fn a_zero_limit_is_refused() {
        let mut manifest = valid();
        manifest.limits.fuel = Some(0);
        let error = manifest.validate().expect_err("fuel");
        assert!(error.message().contains("greater than zero"), "{error}");
    }

    #[test]
    fn the_cli_name_falls_back_only_to_a_free_label() {
        let partial = Manifest::parse(VALID).expect("parse");
        assert_eq!(partial.cli_name(), Some("notes"));

        let text = VALID
            .replace("alias = \"notes\"\n", "")
            .replace("org.example.notes", "org.example.install");
        let manifest = Manifest::parse(&text).expect("parse");
        assert_eq!(manifest.cli_name(), None);
    }

    #[test]
    fn a_module_must_be_loadable() {
        let mut manifest = valid();
        manifest.slot[0].module = "web/notes.txt".to_string();
        let error = manifest.validate().expect_err("module");
        assert!(error.message().contains(".js"), "{error}");
    }

    const V4: &str = r#"
manifest_version = 4

[app]
id = "org.example.proxy"
namespace = "example:proxy"
name = "Proxy"
version = "0.1.0"

[service]
path = "bin/proxy"
sha256 = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
class = "socket"
argv = ["--socket", "{socket}", "--data", "{data}", "--broker", "{broker}"]
listen = ["tcp:8080", "tcp:127.0.0.1:8443", "tcp:[::1]:443", "udp:5353"]
egress = ["any"]
roots = ["/etc/ssl:ro", "/srv/data"]

[[export]]
interface = "example:proxy/edge@1.0.0"
"#;

    fn v4(text: &str) -> Result<(), Error> {
        Manifest::parse(text)?.validate()
    }

    #[test]
    fn a_v4_manifest_validates_its_intent() {
        let manifest = Manifest::parse(V4).expect("parse");
        manifest.validate().expect("validate");
        let service = manifest.service.as_ref().expect("service");
        assert_eq!(service.roots, ["/etc/ssl:ro", "/srv/data"]);
        assert_eq!(service.listen.len(), 4);
        assert_eq!(service.egress, ["any"]);
        assert!(service.uses_broker());
    }

    #[test]
    fn v3_cannot_declare_the_new_fields_or_the_broker() {
        let roots = SERVICE.replace(
            "argv = [\"--socket\", \"{socket}\"]",
            "argv = [\"--socket\", \"{socket}\"]\nroots = [\"/srv\"]",
        );
        let error = v4(&roots).expect_err("roots in v3");
        assert!(error.message().contains("manifest_version = 4"), "{error}");

        let broker = SERVICE.replace(
            "argv = [\"--socket\", \"{socket}\"]",
            "argv = [\"--socket\", \"{socket}\", \"{broker}\"]",
        );
        let error = v4(&broker).expect_err("broker in v3");
        assert!(error.message().contains("manifest_version = 4"), "{error}");
    }

    #[test]
    fn roots_must_be_absolute_canonical_and_unique() {
        for root in ["srv", "/srv/../etc", "/srv//data", "{data}", "/srv\\data"] {
            let text = V4.replace(
                "roots = [\"/etc/ssl:ro\", \"/srv/data\"]",
                &format!("roots = [\"{root}\"]"),
            );
            assert!(v4(&text).is_err(), "`{root}` should be refused");
        }
        let text = V4.replace(
            "roots = [\"/etc/ssl:ro\", \"/srv/data\"]",
            "roots = [\"/srv:ro\", \"/srv\"]",
        );
        assert!(
            v4(&text).is_err(),
            "a root declared twice should be refused"
        );
    }

    #[test]
    fn the_whole_filesystem_is_a_valid_root() {
        let text = V4.replace(
            "roots = [\"/etc/ssl:ro\", \"/srv/data\"]",
            "roots = [\"/\"]",
        );
        let manifest = Manifest::parse(&text).expect("parse");
        manifest.validate().expect("`/` is a legal broad root");
        assert_eq!(manifest.service.as_ref().expect("service").roots, ["/"]);
    }

    #[test]
    fn an_unknown_root_mode_is_refused() {
        for root in ["/srv:rw", "/srv:RO", "/srv:"] {
            let text = V4.replace(
                "roots = [\"/etc/ssl:ro\", \"/srv/data\"]",
                &format!("roots = [\"{root}\"]"),
            );
            let error = v4(&text).expect_err(root);
            assert!(error.message().contains("unknown mode"), "{error}");
        }
    }

    #[test]
    fn listeners_and_egress_have_a_closed_grammar() {
        for listener in [
            "http:8080",
            "tcp:0",
            "tcp:65536",
            "tcp:0443",
            "tcp:+443",
            "udp:127.0.0.1:53",
            "udp:[::1]:53",
            "tcp:[::1]",
        ] {
            let text = V4.replace(
                "listen = [\"tcp:8080\", \"tcp:127.0.0.1:8443\", \"tcp:[::1]:443\", \"udp:5353\"]",
                &format!("listen = [\"{listener}\"]"),
            );
            assert!(v4(&text).is_err(), "`{listener}` should be refused");
        }
        for egress in [
            "https://example.com:443",
            "example.com",
            "example.com:0",
            "10.0.0.0/33:5432",
            "*.example.com:443",
            "any, example.com:443",
        ] {
            let text = V4.replace(
                "egress = [\"any\"]",
                &format!("egress = [\"{}\"]", egress.replace(", ", "\", \"")),
            );
            assert!(v4(&text).is_err(), "`{egress}` should be refused");
        }
        let good = V4.replace(
            "egress = [\"any\"]",
            "egress = [\"example.com:443\", \"10.0.0.0/8:5432\", \"[::1]:8443\"]",
        );
        v4(&good).expect("the documented egress forms are accepted");
    }

    #[test]
    fn a_second_data_or_broker_is_refused() {
        let data = V4.replace(
            "\"--broker\", \"{broker}\"",
            "\"--broker\", \"{broker}\", \"{data}\"",
        );
        let error = v4(&data).expect_err("second data");
        assert!(error.message().contains("at most one `{data}`"), "{error}");

        let broker = V4.replace(
            "\"--broker\", \"{broker}\"",
            "\"--broker\", \"{broker}\", \"{broker}\"",
        );
        let error = v4(&broker).expect_err("second broker");
        assert!(
            error.message().contains("at most one `{broker}`"),
            "{error}"
        );
    }

    #[test]
    fn a_v4_bundle_without_the_new_fields_equals_v3() {
        let text = V4
            .replace(
                "listen = [\"tcp:8080\", \"tcp:127.0.0.1:8443\", \"tcp:[::1]:443\", \"udp:5353\"]\n",
                "",
            )
            .replace("egress = [\"any\"]\n", "")
            .replace("roots = [\"/etc/ssl:ro\", \"/srv/data\"]\n", "")
            .replace(", \"--broker\", \"{broker}\"", "");
        let manifest = Manifest::parse(&text).expect("parse");
        manifest.validate().expect("validate");
        let service = manifest.service.as_ref().expect("service");
        assert!(service.roots.is_empty());
        assert!(service.listen.is_empty());
        assert!(service.egress.is_empty());
        assert!(!service.uses_broker());
    }

    fn with_ui(schema: u32, source: &str, behavior: &str, doc_hash: &str) -> String {
        format!(
            "{VALID}\n[ui]\nschema = {schema}\nsource = \"{source}\"\nsha256 = \"{doc_hash}\"\n{behavior}"
        )
    }

    #[test]
    fn a_declarative_ui_is_validated_and_served() {
        let doc_hash = "c".repeat(64);
        let behavior_hash = "d".repeat(64);
        let behavior = format!(
            "\n[[ui.behavior]]\ncomponent = \"confirm-button\"\nsource = \"ui/confirm-button.wasm\"\nsha256 = \"{behavior_hash}\"\n"
        );
        let text = with_ui(1, "ui/app.xml", &behavior, &doc_hash);
        let manifest = Manifest::parse(&text).expect("parse");
        manifest.validate().expect("validate");
        assert_eq!(manifest.asset_sha256("ui/app.xml"), Some(doc_hash.as_str()));
        assert_eq!(
            manifest.asset_sha256("ui/confirm-button.wasm"),
            Some(behavior_hash.as_str())
        );
        assert_eq!(manifest.asset_sha256("ui/missing.xml"), None);
    }

    #[test]
    fn an_unknown_ui_schema_is_refused() {
        let text = with_ui(2, "ui/app.xml", "", &"c".repeat(64));
        let manifest = Manifest::parse(&text).expect("parse");
        let error = manifest.validate().expect_err("schema");
        assert!(error.to_string().contains("schema 2"), "{error}");
    }

    #[test]
    fn a_ui_document_outside_ui_is_refused() {
        let text = with_ui(1, "web/app.xml", "", &"c".repeat(64));
        let manifest = Manifest::parse(&text).expect("parse");
        let error = manifest.validate().expect_err("path");
        assert!(error.to_string().contains("under `ui/`"), "{error}");
    }

    #[test]
    fn a_ui_document_must_be_xml() {
        let text = with_ui(1, "ui/app.js", "", &"c".repeat(64));
        let manifest = Manifest::parse(&text).expect("parse");
        let error = manifest.validate().expect_err("extension");
        assert!(error.to_string().contains("not a .xml file"), "{error}");
    }

    #[test]
    fn two_behaviour_modules_for_one_component_are_refused() {
        let hash = "c".repeat(64);
        let behavior = format!(
            "\n[[ui.behavior]]\ncomponent = \"confirm-button\"\nsource = \"ui/a.wasm\"\nsha256 = \"{hash}\"\n\n[[ui.behavior]]\ncomponent = \"confirm-button\"\nsource = \"ui/b.wasm\"\nsha256 = \"{hash}\"\n"
        );
        let text = with_ui(1, "ui/app.xml", &behavior, &hash);
        let manifest = Manifest::parse(&text).expect("parse");
        let error = manifest.validate().expect_err("duplicate");
        assert!(
            error.to_string().contains("two behaviour modules"),
            "{error}"
        );
    }
}
