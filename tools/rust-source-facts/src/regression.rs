//! Regression controls over real temporary Rust source files.
//!
//! Cargo metadata below is deliberately test data. These tests execute the real
//! parser, observer, resolver and final source verification; they do not invoke
//! Cargo metadata or qualify the actual Keeper source graph.

use crate::input::{Dependency, Input, Package, Target};
use crate::model::Report;
use crate::observe::observe;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const ORACLE_LIB: &str = "fixture-oracle/src/lib.rs";
const ORACLE_SHARED: &str = "fixture-oracle/src/shared.rs";
const ORACLE_OTHER: &str = "fixture-oracle/src/other.rs";
const INIT_LIB: &str = "init-fixture/src/lib.rs";
static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

struct Fixture {
    root: PathBuf,
    files: BTreeSet<String>,
}

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "keeper-rust-facts-regression-{}-{nonce}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let mut fixture = Self {
            root: root.canonicalize().unwrap(),
            files: BTreeSet::new(),
        };
        fixture.put(
            "fixture-oracle/Cargo.toml",
            "[package]\nname = \"oracle-fixture\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[workspace]\n",
        );
        fixture.put(
            "init-fixture/Cargo.toml",
            "[package]\nname = \"init-fixture\"\nversion = \"0.0.0\"\nedition = \"2024\"\n[workspace]\n[dependencies]\noracle-fixture = { path = \"../fixture-oracle\" }\n",
        );
        fixture.put(ORACLE_LIB, "pub mod shared;\npub use shared::make;\n");
        fixture.put(
            ORACLE_SHARED,
            "pub struct Token;\nimpl Token { pub fn known() -> u8 { 1 } }\npub fn make() -> u8 { 2 }\n",
        );
        fixture.put(
            INIT_LIB,
            "pub fn baseline() -> u8 { oracle_fixture::make() }\n",
        );
        fixture
    }

    fn put(&mut self, path: &str, contents: &str) {
        let target = self.root.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, contents).unwrap();
        self.files.insert(path.into());
    }

    fn remove(&mut self, path: &str) {
        fs::remove_file(self.root.join(path)).unwrap();
        assert!(self.files.remove(path));
    }

    fn input(&self, mut extra_dependencies: Vec<Dependency>) -> Input {
        let package = |root: &str, name: &str, dependencies: Vec<Dependency>| Package {
            name: name.into(),
            manifest_path: self.root.join(root).join("Cargo.toml"),
            targets: vec![Target {
                name: name.replace('-', "_"),
                kind: vec!["lib".into()],
                src_path: self.root.join(root).join("src/lib.rs"),
            }],
            dependencies,
            features: BTreeMap::new(),
        };
        let mut dependencies = vec![Dependency {
            name: "oracle-fixture".into(),
            rename: None,
            path: Some(self.root.join("fixture-oracle")),
            kind: None,
            target: None,
            optional: false,
        }];
        dependencies.append(&mut extra_dependencies);
        let mut input = Input {
            root: self.root.clone(),
            packages: vec![
                package("fixture-oracle", "oracle-fixture", Vec::new()),
                package("init-fixture", "init-fixture", dependencies),
            ],
            compiler: "test-only metadata; no Cargo or compiler observation".into(),
            snapshots: BTreeMap::new(),
            sources: self
                .files
                .iter()
                .filter(|path| path.ends_with(".rs"))
                .cloned()
                .collect(),
        };
        for path in &self.files {
            input.read(path).unwrap();
        }
        input
    }

    fn report(&self, dependencies: Vec<Dependency>) -> Report {
        let input = self.input(dependencies);
        let sources = input.sources.clone();
        let snapshots = input.snapshots.clone();
        let report = observe(input).unwrap_or_else(|error| panic!("fixture observation: {error}"));
        assert_eq!(report.source_files, sources);
        assert_eq!(report.snapshots, snapshots);
        assert!(!report.repository_admission);
        report
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let result = fs::remove_dir_all(&self.root);
        if !std::thread::panicking() {
            result.unwrap();
        }
    }
}

fn complete(report: &Report) {
    assert!(report.complete, "diagnostics: {:?}", report.diagnostics);
    assert!(report.diagnostics.is_empty());
    assert!(!report.edges.is_empty());
    assert!(report.source_files.len() >= 3);
}

fn refuses(report: &Report, path: &str, code: &str, detail: &str) {
    assert!(!report.complete, "unsupported source was marked complete");
    assert!(
        report.diagnostics.iter().any(|diagnostic| {
            diagnostic.path == path && diagnostic.code == code && diagnostic.detail.contains(detail)
        }),
        "missing {code}/{detail} at {path}: {:?}",
        report.diagnostics
    );
}

fn external(name: &str, kind: Option<&str>, target: Option<&str>) -> Dependency {
    Dependency {
        name: name.into(),
        rename: None,
        path: None,
        kind: kind.map(str::to_owned),
        target: target.map(str::to_owned),
        optional: false,
    }
}

fn export_sample(directory: &std::path::Path, name: &str, fixture: &Fixture, report: &Report) {
    let sources: BTreeMap<_, _> = fixture
        .files
        .iter()
        .map(|path| {
            (
                path.clone(),
                fs::read_to_string(fixture.root.join(path)).unwrap(),
            )
        })
        .collect();
    assert_eq!(sources.len(), report.snapshots.len());
    for (path, source) in &sources {
        assert_eq!(
            report.snapshots[path],
            crate::input::digest(source.as_bytes())
        );
    }
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(directory.join(name))
        .unwrap();
    serde_json::to_writer_pretty(
        file,
        &serde_json::json!({
            "testOnly": true,
            "report": report,
            "sources": sources,
        }),
    )
    .unwrap();
}

#[test]
fn parsed_public_and_deep_fixtures_retain_distinct_import_boundaries() {
    let export = std::env::var_os("KEEPER_RUST_FACTS_TEST_EXPORT_DIR").map(|path| {
        let path = PathBuf::from(path);
        assert!(path.is_absolute(), "export directory must be absolute");
        let metadata = fs::symlink_metadata(&path).unwrap();
        assert!(metadata.is_dir() && !metadata.file_type().is_symlink());
        path.canonicalize().unwrap()
    });
    let mut fixture = Fixture::new();
    let public = fixture.report(Vec::new());
    complete(&public);
    assert!(public.edges.iter().any(|edge| {
        edge.from == INIT_LIB
            && edge.to == ORACLE_LIB
            && edge.reference == "oracle_fixture::make"
            && edge.definition.as_deref() == Some(ORACLE_SHARED)
            && edge.via.len() == 1
            && edge.via[0].path == ORACLE_LIB
            && edge.via[0].symbol == "make"
            && edge.via[0].kind == "reexport"
    }));
    if let Some(directory) = &export {
        export_sample(directory, "public.json", &fixture, &public);
    }

    fixture.put(
        INIT_LIB,
        "pub fn baseline() -> u8 { oracle_fixture::shared::make() }\n",
    );
    let deep = fixture.report(Vec::new());
    complete(&deep);
    assert!(deep.edges.iter().any(|edge| {
        edge.from == INIT_LIB
            && edge.to == ORACLE_SHARED
            && edge.reference == "oracle_fixture::shared::make"
            && edge.definition.as_deref() == Some(ORACLE_SHARED)
            && edge.via.is_empty()
    }));
    assert_ne!(public.snapshots[INIT_LIB], deep.snapshots[INIT_LIB]);
    if let Some(directory) = &export {
        export_sample(directory, "deep.json", &fixture, &deep);
    }
}

#[test]
fn owned_associated_tail_requires_an_observed_item() {
    let mut fixture = Fixture::new();
    fixture.put(
        INIT_LIB,
        "pub fn call() -> u8 { oracle_fixture::shared::Token::known() }\n",
    );
    let accepted = fixture.report(Vec::new());
    complete(&accepted);
    assert!(accepted.edges.iter().any(|edge| {
        edge.from == INIT_LIB
            && edge.to == ORACLE_SHARED
            && edge.kind == "reference"
            && edge.mode == "runtime"
    }));

    fixture.put(
        INIT_LIB,
        "pub fn call() -> u8 { oracle_fixture::shared::Token::missing() }\n",
    );
    let rejected = fixture.report(Vec::new());
    refuses(
        &rejected,
        INIT_LIB,
        "unresolved-reference",
        "Token::missing",
    );
    assert!(
        !rejected
            .edges
            .iter()
            .any(|edge| edge.from == INIT_LIB && edge.kind == "reference")
    );
}

#[test]
fn external_glob_cannot_supply_an_unknown_owned_name() {
    let mut fixture = Fixture::new();
    fixture.put(
        INIT_LIB,
        "use std::time::Duration;\npub fn call() { let _value = Duration::from_secs(1); }\n",
    );
    complete(&fixture.report(Vec::new()));

    fixture.put(
        INIT_LIB,
        "use std::*;\npub fn call() { missing_owned::run(); }\n",
    );
    let rejected = fixture.report(Vec::new());
    refuses(&rejected, INIT_LIB, "unresolved-reference", "external glob");
    assert!(!rejected.external_references.iter().any(|reference| {
        reference.from == INIT_LIB && reference.reference.starts_with("missing_owned")
    }));
}

#[test]
fn republication_preserves_its_owner_and_duplicate_aliases_refuse() {
    let mut fixture = Fixture::new();
    fixture.put(ORACLE_OTHER, "pub fn run() -> u8 { 3 }\n");
    fixture.put(
        ORACLE_LIB,
        "pub mod shared;\npub mod other;\npub use shared::make as selected;\n",
    );
    fixture.put(
        INIT_LIB,
        "pub fn call() -> u8 { oracle_fixture::selected() }\n",
    );
    let accepted = fixture.report(Vec::new());
    complete(&accepted);
    assert!(
        accepted
            .edges
            .iter()
            .any(|edge| { edge.from == ORACLE_LIB && edge.to == ORACLE_SHARED && edge.reexport })
    );
    assert!(accepted.edges.iter().any(|edge| {
        edge.from == INIT_LIB
            && edge.to == ORACLE_LIB
            && edge.kind == "reference"
            && edge.reference == "oracle_fixture::selected"
            && edge.definition.as_deref() == Some(ORACLE_SHARED)
            && edge.external_package.is_none()
            && edge.via.len() == 1
            && edge.via[0].path == ORACLE_LIB
            && edge.via[0].symbol == "selected"
            && edge.via[0].kind == "reexport"
    }));

    fixture.put(
        ORACLE_LIB,
        "pub mod shared;\npub mod other;\npub use shared::make as selected;\npub use other::run as selected;\n",
    );
    let rejected = fixture.report(Vec::new());
    refuses(
        &rejected,
        INIT_LIB,
        "unresolved-reference",
        "ambiguous explicit alias: selected",
    );
}

#[test]
fn type_alias_preserves_its_surface_and_rejects_unknown_tails_and_cycles() {
    let mut fixture = Fixture::new();
    fixture.put(
        ORACLE_LIB,
        "pub mod shared;\npub type Alias = shared::Token;\n",
    );
    fixture.put(
        INIT_LIB,
        "pub fn call() -> u8 { oracle_fixture::Alias::known() }\n",
    );
    let accepted = fixture.report(Vec::new());
    complete(&accepted);
    assert!(accepted.edges.iter().any(|edge| {
        edge.from == INIT_LIB
            && edge.to == ORACLE_LIB
            && edge.reference == "oracle_fixture::Alias::known"
            && edge.definition.as_deref() == Some(ORACLE_SHARED)
            && edge.via.len() == 1
            && edge.via[0].path == ORACLE_LIB
            && edge.via[0].symbol == "Alias"
            && edge.via[0].kind == "type-alias"
    }));
    assert!(accepted.edges.iter().any(|edge| {
        edge.from == ORACLE_LIB
            && edge.to == ORACLE_SHARED
            && edge.reference == "shared::Token"
            && edge.definition.as_deref() == Some(ORACLE_SHARED)
            && edge.reexport
            && edge.mode == "type-only"
    }));

    fixture.put(
        INIT_LIB,
        "pub fn call() -> u8 { oracle_fixture::Alias::missing() }\n",
    );
    refuses(
        &fixture.report(Vec::new()),
        INIT_LIB,
        "unresolved-reference",
        "Token::missing",
    );

    fixture.put(
        ORACLE_LIB,
        "pub mod shared;\npub type First = Second;\npub type Second = First;\n",
    );
    fixture.put(INIT_LIB, "pub fn call(_value: oracle_fixture::First) {}\n");
    refuses(
        &fixture.report(Vec::new()),
        INIT_LIB,
        "unresolved-reference",
        "cyclic",
    );
}

#[test]
fn inner_local_alias_shadows_then_restores_the_outer_owner() {
    let mut fixture = Fixture::new();
    fixture.put(ORACLE_OTHER, "pub fn run() -> u8 { 3 }\n");
    fixture.put(ORACLE_LIB, "pub mod shared;\npub mod other;\n");
    fixture.put(
        INIT_LIB,
        "pub fn call() {\n    use oracle_fixture::shared::make as pick;\n    let _outer = pick();\n    {\n        use oracle_fixture::other::run as pick;\n        let _inner = pick();\n    }\n    let _again = pick();\n}\n",
    );
    let accepted = fixture.report(Vec::new());
    complete(&accepted);
    for (line, owner) in [(3, ORACLE_SHARED), (6, ORACLE_OTHER), (8, ORACLE_SHARED)] {
        let edges: Vec<_> = accepted
            .edges
            .iter()
            .filter(|edge| edge.from == INIT_LIB && edge.kind == "reference" && edge.line == line)
            .collect();
        assert_eq!(
            edges.len(),
            2,
            "one reference in each test context at line {line}"
        );
        assert!(edges.iter().all(|edge| edge.to == owner));
    }

    fixture.put(
        INIT_LIB,
        "pub fn call() {\n    use oracle_fixture::shared::make as pick;\n    use oracle_fixture::other::run as pick;\n    let _value = pick();\n}\n",
    );
    refuses(
        &fixture.report(Vec::new()),
        INIT_LIB,
        "ambiguous-local-alias",
        "pick",
    );
}

#[test]
fn inline_module_uses_the_physical_parent_without_repeating_the_logical_prefix() {
    let mut fixture = Fixture::new();
    fixture.put(
        INIT_LIB,
        "mod outer;\npub fn call() -> u8 { outer::inner::leaf::run() }\n",
    );
    fixture.put(
        "init-fixture/src/outer.rs",
        "pub mod inner { pub mod leaf; }\n",
    );
    let leaf = "init-fixture/src/outer/inner/leaf.rs";
    fixture.put(leaf, "pub fn run() -> u8 { 5 }\n");
    let accepted = fixture.report(Vec::new());
    complete(&accepted);
    let modules: Vec<_> = accepted
        .modules
        .iter()
        .filter(|module| module.logical_path == "outer::inner::leaf")
        .collect();
    assert_eq!(modules.len(), 2);
    assert!(
        modules
            .iter()
            .all(|module| module.path == leaf && module.active)
    );
    assert!(
        accepted
            .edges
            .iter()
            .any(|edge| { edge.from == INIT_LIB && edge.to == leaf && edge.kind == "reference" })
    );

    fixture.remove(leaf);
    fixture.put(
        "init-fixture/src/outer/outer/inner/leaf.rs",
        "pub fn run() -> u8 { 5 }\n",
    );
    let error = match observe(fixture.input(Vec::new())) {
        Ok(_) => panic!("logical-prefix decoy must not satisfy the missing physical module"),
        Err(error) => error.to_string(),
    };
    assert!(
        error.contains("missing or ambiguous module leaf"),
        "{error}"
    );
}

#[test]
fn target_and_development_dependencies_follow_the_selected_context() {
    let mut fixture = Fixture::new();
    let dependencies = vec![
        external("libc", None, Some("cfg(unix)")),
        external("windows-sys", None, Some("cfg(windows)")),
        external("tempfile", Some("dev"), None),
    ];
    fixture.put(
        INIT_LIB,
        "#[cfg(unix)]\npub fn platform() { unsafe { libc::getpid(); } }\n#[cfg(windows)]\npub fn other_platform() { unsafe { windows_sys::Win32::System::Threading::GetCurrentProcessId(); } }\n#[cfg(test)]\npub fn test_only() { tempfile::tempdir(); }\n",
    );
    let accepted = fixture.report(dependencies.clone());
    complete(&accepted);
    assert!(accepted.external_references.iter().any(|reference| {
        reference.package == "libc" && reference.context.ends_with("test=false")
    }));
    let development: Vec<_> = accepted
        .external_references
        .iter()
        .filter(|reference| reference.package == "tempfile")
        .collect();
    assert!(!development.is_empty());
    assert!(
        development
            .iter()
            .all(|reference| reference.context.ends_with("test=true"))
    );
    assert!(
        !accepted
            .external_references
            .iter()
            .any(|reference| reference.package == "windows-sys")
    );

    fixture.put(
        INIT_LIB,
        "pub fn wrong_platform() { windows_sys::unavailable(); }\n",
    );
    let platform_rejected = fixture.report(dependencies.clone());
    refuses(
        &platform_rejected,
        INIT_LIB,
        "unresolved-reference",
        "windows_sys::unavailable",
    );
    assert!(
        !platform_rejected
            .external_references
            .iter()
            .any(|reference| { reference.package == "windows-sys" })
    );

    fixture.put(
        INIT_LIB,
        "#[cfg(not(test))]\npub fn production() { tempfile::tempdir(); }\n",
    );
    let development_rejected = fixture.report(dependencies);
    refuses(
        &development_rejected,
        INIT_LIB,
        "unresolved-reference",
        "tempfile::tempdir",
    );
    assert!(
        !development_rejected
            .external_references
            .iter()
            .any(|reference| { reference.package == "tempfile" })
    );
}

#[test]
fn late_nested_and_inactive_bindings_do_not_hide_unresolved_references() {
    let mut fixture = Fixture::new();
    fixture.put(
        INIT_LIB,
        "pub fn call(argument: u8) -> u8 {\n    let value = argument;\n    { let nested = value; let _copy = nested; }\n    value\n}\n",
    );
    complete(&fixture.report(Vec::new()));

    for (name, source) in [
        (
            "late",
            "pub fn call() { let _value = late; let late = 1; }\n",
        ),
        (
            "nested",
            "pub fn call() { { let nested = 1; let _copy = nested; } let _value = nested; }\n",
        ),
        (
            "inactive",
            "pub fn call() { #[cfg(windows)] let inactive = 1; let _value = inactive; }\n",
        ),
    ] {
        fixture.put(INIT_LIB, source);
        let rejected = fixture.report(Vec::new());
        refuses(
            &rejected,
            INIT_LIB,
            "unresolved-reference",
            &format!("unresolved reference: {name}"),
        );
    }
}

#[cfg(unix)]
#[test]
fn lexical_parent_resolution_rejects_a_symlink_before_normalizing_it_away() {
    let fixture = Fixture::new();
    let mut input = fixture.input(Vec::new());
    assert_eq!(
        input
            .relative(&fixture.root.join("init-fixture/src/../src/lib.rs"))
            .unwrap(),
        INIT_LIB
    );
    let target = fixture.root.join("fixture-oracle/src/link-target");
    fs::create_dir(&target).unwrap();
    std::os::unix::fs::symlink(target, fixture.root.join("init-fixture/src/linked")).unwrap();
    // Both the lexical-normalized and symlink-followed destinations exist.
    // A missing file must not accidentally make this refusal test pass.
    let lexical = fixture.root.join("init-fixture/src/linked/../lib.rs");
    assert_eq!(
        lexical.canonicalize().unwrap(),
        fixture.root.join(ORACLE_LIB)
    );
    let error = input.relative(&lexical).unwrap_err().to_string();
    assert!(error.contains("symlink source path"), "{error}");
    let error = input
        .read("init-fixture/src/linked/../lib.rs")
        .unwrap_err()
        .to_string();
    assert!(error.contains("symlink source path"), "{error}");
    assert!(input.relative(&fixture.root.join("..")).is_err());
    let error = input.verify().unwrap_err().to_string();
    assert!(error.contains("source census symlink"), "{error}");
}

#[test]
fn source_read_accepts_the_exact_bound_and_refuses_an_extra_byte() {
    let mut fixture = Fixture::new();
    let maximum = 2 * 1024 * 1024;
    let mut source = format!("//{}", " ".repeat(maximum - 2));
    fixture.put(INIT_LIB, &source);
    let mut input = fixture.input(Vec::new());
    assert_eq!(input.read(INIT_LIB).unwrap().len(), maximum);
    let retained = input.snapshots.clone();

    source.push(' ');
    fixture.put(INIT_LIB, &source);
    let error = input.read(INIT_LIB).unwrap_err().to_string();
    assert!(error.contains("bounded regular input required"), "{error}");
    assert_eq!(input.snapshots, retained);
}

#[test]
fn unknown_cfg_on_associated_items_is_a_completeness_failure() {
    let mut fixture = Fixture::new();
    for source in [
        "pub struct Holder;\nimpl Holder { #[cfg(unix)] const LIMIT: u8 = 1; }\n",
        "pub struct Holder;\npub trait Marker { type Value; }\nimpl Marker for Holder { #[cfg(unix)] type Value = u8; }\n",
        "pub trait Marker { #[cfg(unix)] const LIMIT: u8 = 1; }\n",
        "pub trait Marker { #[cfg(unix)] type Value; }\n",
        "pub trait Marker { #[cfg(unix)] fn method(); }\n",
    ] {
        fixture.put(INIT_LIB, source);
        complete(&fixture.report(Vec::new()));
        fixture.put(INIT_LIB, &source.replace("cfg(unix)", "cfg(custom)"));
        refuses(
            &fixture.report(Vec::new()),
            INIT_LIB,
            "unsupported-cfg",
            "unsupported cfg flag",
        );
    }
}
