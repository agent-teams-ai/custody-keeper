//! Regression controls over real temporary Rust source files.
//!
//! Cargo metadata below is deliberately test data. These tests execute the real
//! parser, observer, resolver and final source verification; they do not invoke
//! Cargo metadata or qualify the actual Keeper source graph.

use crate::input::{Dependency, Input, Package, Target};
use crate::model::{ContextKind, Edge, Report};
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
const INIT_PRIVATE: &str = "init-fixture/src/private.rs";
const INIT_CHILD: &str = "init-fixture/features/child/wiring.rs";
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

fn export_directory() -> Option<PathBuf> {
    std::env::var_os("KEEPER_RUST_FACTS_TEST_EXPORT_DIR").map(|path| {
        let path = PathBuf::from(path);
        assert!(path.is_absolute(), "export directory must be absolute");
        let metadata = fs::symlink_metadata(&path).unwrap();
        assert!(metadata.is_dir() && !metadata.file_type().is_symlink());
        path.canonicalize().unwrap()
    })
}

fn init_origin(report: &Report, edge: &Edge, kind: ContextKind, logical: &str) {
    assert_eq!(edge.context_kind, kind);
    assert_eq!(edge.logical_path, logical);
    let context = &report.contexts[&edge.context];
    assert_eq!(context.kind, kind);
    assert_eq!(context.package, "init-fixture/Cargo.toml");
    assert_eq!(context.target, "init_fixture");
    assert_eq!(context.target_kind, "lib");
    assert_eq!(context.source, INIT_LIB);
}

#[test]
fn parsed_public_and_deep_fixtures_retain_distinct_import_boundaries() {
    let export = export_directory();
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
fn inline_tests_retain_private_edges_without_hiding_production_or_alias_changes() {
    let export = export_directory();
    let mut fixture = Fixture::new();
    fixture.put(INIT_PRIVATE, "pub fn local() -> u8 { 3 }\n");
    let own_source = "mod private;\npub fn baseline() -> u8 { oracle_fixture::make() }\n#[cfg(test)]\nmod tests { pub fn check() -> u8 { super::private::local() } }\n";
    fixture.put(INIT_LIB, own_source);
    let own = fixture.report(Vec::new());
    complete(&own);
    let private: Vec<_> = own
        .edges
        .iter()
        .filter(|edge| {
            edge.from == INIT_LIB
                && edge.to == INIT_PRIVATE
                && edge.reference == "super::private::local"
        })
        .collect();
    assert_eq!(private.len(), 1);
    assert!(private[0].context.ends_with(":test=true"));
    init_origin(&own, private[0], ContextKind::Test, "tests");
    assert!(own.modules.iter().any(|module| module.path == INIT_LIB
        && module.logical_path == "tests"
        && !module.active
        && module.context.ends_with(":test=false")));
    assert!(own.modules.iter().any(|module| module.path == INIT_LIB
        && module.logical_path == "tests"
        && module.active
        && module.context.ends_with(":test=true")));
    if let Some(directory) = &export {
        export_sample(directory, "inline-own.json", &fixture, &own);
    }

    fixture.put(
        INIT_LIB,
        &own_source.replace("super::private::local()", "oracle_fixture::shared::make()"),
    );
    let foreign = fixture.report(Vec::new());
    complete(&foreign);
    let foreign_private: Vec<_> = foreign
        .edges
        .iter()
        .filter(|edge| {
            edge.from == INIT_LIB
                && edge.to == ORACLE_SHARED
                && edge.reference == "oracle_fixture::shared::make"
        })
        .collect();
    assert_eq!(foreign_private.len(), 1);
    assert!(foreign_private[0].context.ends_with(":test=true"));
    init_origin(&foreign, foreign_private[0], ContextKind::Test, "tests");
    assert!(foreign_private[0].via.is_empty());
    if let Some(directory) = &export {
        export_sample(directory, "inline-foreign.json", &fixture, &foreign);
    }

    fixture.put(INIT_LIB, &format!("{own_source}\n#[cfg(not(test))]\npub fn production_only() -> u8 {{ oracle_fixture::shared::make() }}\n"));
    let production = fixture.report(Vec::new());
    complete(&production);
    let production_private: Vec<_> = production
        .edges
        .iter()
        .filter(|edge| {
            edge.from == INIT_LIB
                && edge.to == ORACLE_SHARED
                && edge.reference == "oracle_fixture::shared::make"
        })
        .collect();
    assert_eq!(production_private.len(), 1);
    assert!(production_private[0].context.ends_with(":test=false"));
    init_origin(
        &production,
        production_private[0],
        ContextKind::Production,
        "",
    );
    assert!(production.edges.iter().any(|edge| edge.from == INIT_LIB
        && edge.to == INIT_PRIVATE
        && edge.reference == "super::private::local"
        && edge.context.ends_with(":test=true")));
    if let Some(directory) = &export {
        export_sample(
            directory,
            "production-with-inline.json",
            &fixture,
            &production,
        );
    }

    fixture.put(INIT_LIB, "mod private;\n#[cfg(not(test))]\nuse oracle_fixture::make as selected;\n#[cfg(test)]\nuse oracle_fixture::shared::make as selected;\npub fn baseline() -> u8 { selected() }\n");
    let alias = fixture.report(Vec::new());
    complete(&alias);
    let call = |testing: bool| {
        alias
            .edges
            .iter()
            .find(|edge| {
                edge.from == INIT_LIB
                    && edge.reference == "selected"
                    && edge.kind == "reference"
                    && edge.context.ends_with(&format!(":test={testing}"))
            })
            .unwrap()
    };
    let production_call = call(false);
    let test_call = call(true);
    init_origin(&alias, production_call, ContextKind::Production, "");
    init_origin(&alias, test_call, ContextKind::Test, "");
    assert_ne!(production_call.context, test_call.context);
    assert_eq!(production_call.line, test_call.line);
    assert_eq!(production_call.definition.as_deref(), Some(ORACLE_SHARED));
    assert_eq!(test_call.definition, production_call.definition);
    assert_eq!(production_call.to, ORACLE_LIB);
    assert_eq!(production_call.via.len(), 1);
    assert_eq!(test_call.to, ORACLE_SHARED);
    assert!(test_call.via.is_empty());
    if let Some(directory) = &export {
        export_sample(directory, "changed-test-alias.json", &fixture, &alias);
    }
}

#[test]
fn parsed_composition_keeps_production_wiring_and_inline_test_uses_distinct() {
    let export = export_directory();
    let mut fixture = Fixture::new();
    fixture.put(INIT_PRIVATE, "pub fn local() -> u8 { 3 }\n");
    fixture.put(INIT_CHILD, "pub fn build() -> u8 { 4 }\n");
    let wired_source = "mod private;\n#[path = \"../features/child/wiring.rs\"]\nmod child;\npub fn baseline() -> u8 { oracle_fixture::make() }\npub fn assemble() -> u8 { child::build() }\n#[cfg(test)]\nmod tests { pub fn check() -> u8 { super::private::local() } }\n";
    fixture.put(INIT_LIB, wired_source);
    let wired = fixture.report(Vec::new());
    complete(&wired);
    let calls: Vec<_> = wired
        .edges
        .iter()
        .filter(|edge| {
            edge.from == INIT_LIB && edge.to == INIT_CHILD && edge.reference == "child::build"
        })
        .collect();
    assert_eq!(calls.len(), 2);
    assert!(
        calls
            .iter()
            .any(|edge| edge.context.ends_with(":test=false"))
    );
    assert!(
        calls
            .iter()
            .any(|edge| edge.context.ends_with(":test=true"))
    );
    assert_eq!(calls[0].line, calls[1].line);
    assert_eq!(calls[0].definition, calls[1].definition);
    for edge in &calls {
        let kind = if edge.context.ends_with(":test=false") {
            ContextKind::Production
        } else {
            ContextKind::Test
        };
        init_origin(&wired, edge, kind, "");
    }
    if let Some(directory) = &export {
        export_sample(directory, "wired-inline.json", &fixture, &wired);
    }

    fixture.put(
        INIT_LIB,
        &wired_source.replace("pub fn assemble()", "#[cfg(test)]\npub fn assemble()"),
    );
    let unwired = fixture.report(Vec::new());
    complete(&unwired);
    let test_wiring: Vec<_> = unwired
        .edges
        .iter()
        .filter(|edge| {
            edge.from == INIT_LIB && edge.to == INIT_CHILD && edge.reference == "child::build"
        })
        .collect();
    assert_eq!(test_wiring.len(), 1);
    assert!(test_wiring[0].context.ends_with(":test=true"));
    init_origin(&unwired, test_wiring[0], ContextKind::Test, "");
    if let Some(directory) = &export {
        export_sample(directory, "unwired-inline.json", &fixture, &unwired);
    }

    fixture.put(
        INIT_LIB,
        &wired_source.replace("super::private::local()", "super::child::build()"),
    );
    let test_use = fixture.report(Vec::new());
    complete(&test_use);
    let original = test_use
        .edges
        .iter()
        .find(|edge| {
            edge.from == INIT_LIB
                && edge.to == INIT_CHILD
                && edge.reference == "child::build"
                && edge.context.ends_with(":test=false")
        })
        .unwrap();
    let added_test = test_use
        .edges
        .iter()
        .find(|edge| {
            edge.from == INIT_LIB
                && edge.to == INIT_CHILD
                && edge.reference == "super::child::build"
        })
        .unwrap();
    assert!(added_test.context.ends_with(":test=true"));
    init_origin(&test_use, original, ContextKind::Production, "");
    init_origin(&test_use, added_test, ContextKind::Test, "tests");
    assert_ne!(original.line, added_test.line);
    assert_eq!(original.definition, added_test.definition);
    if let Some(directory) = &export {
        export_sample(directory, "illegal-test-wiring.json", &fixture, &test_use);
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
