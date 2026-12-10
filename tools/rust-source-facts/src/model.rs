use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub code: String,
    pub path: String,
    pub line: usize,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContextKind {
    Production,
    Test,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextFact {
    pub package: String,
    pub target: String,
    pub target_kind: String,
    pub source: String,
    pub kind: ContextKind,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub line: usize,
    pub kind: String,
    pub mode: String,
    pub context: String,
    pub context_kind: ContextKind,
    pub logical_path: String,
    pub reexport: bool,
    pub reference: String,
    pub definition: Option<String>,
    pub external_package: Option<String>,
    pub via: Vec<Surface>,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Surface {
    pub path: String,
    pub symbol: String,
    pub kind: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct External {
    pub from: String,
    pub line: usize,
    pub package: String,
    pub reference: String,
    pub context: String,
    pub context_kind: ContextKind,
    pub logical_path: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleFact {
    pub context: String,
    pub context_kind: ContextKind,
    pub logical_path: String,
    pub path: String,
    pub active: bool,
    pub inline: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub schema: &'static str,
    pub source_profile: &'static str,
    pub scope: &'static str,
    pub compiler: String,
    pub parser: &'static str,
    pub complete: bool,
    pub repository_admission: bool,
    pub snapshots: BTreeMap<String, String>,
    pub source_files: BTreeSet<String>,
    pub contexts: BTreeMap<String, ContextFact>,
    pub modules: Vec<ModuleFact>,
    pub edges: BTreeSet<Edge>,
    pub external_references: BTreeSet<External>,
    pub assets: BTreeSet<String>,
    pub macro_forms: BTreeSet<String>,
    pub diagnostics: BTreeSet<Diagnostic>,
}

#[derive(Clone, Debug)]
pub struct Import {
    pub path: Vec<String>,
    pub alias: Option<String>,
    pub glob: bool,
    pub reexport: bool,
    pub line: usize,
}

#[derive(Clone)]
pub struct Module {
    pub package: usize,
    pub context: String,
    pub context_kind: ContextKind,
    pub logical_path: String,
    pub path: String,
    pub parent: Option<usize>,
    pub children: BTreeMap<String, usize>,
    pub symbols: BTreeMap<String, bool>,
    pub associated: BTreeMap<String, BTreeMap<String, bool>>,
    pub type_aliases: BTreeMap<String, Vec<String>>,
    pub imports: Vec<Import>,
    pub items: Vec<syn::Item>,
    pub active: bool,
    pub testing: bool,
}

pub fn path_segments(path: &syn::Path) -> Vec<String> {
    path.segments
        .iter()
        .map(|part| part.ident.to_string())
        .collect()
}

pub fn use_imports(
    tree: &syn::UseTree,
    prefix: Vec<String>,
    reexport: bool,
    line: usize,
) -> Vec<Import> {
    use syn::UseTree;
    match tree {
        UseTree::Path(node) => {
            let mut next = prefix;
            next.push(node.ident.to_string());
            use_imports(&node.tree, next, reexport, line)
        }
        UseTree::Group(group) => group
            .items
            .iter()
            .flat_map(|child| use_imports(child, prefix.clone(), reexport, line))
            .collect(),
        UseTree::Glob(_) => vec![Import {
            path: prefix,
            alias: None,
            glob: true,
            reexport,
            line,
        }],
        UseTree::Name(name) => {
            let mut path = prefix;
            if name.ident != "self" {
                path.push(name.ident.to_string());
            }
            let alias = path.last().cloned();
            vec![Import {
                path,
                alias,
                glob: false,
                reexport,
                line,
            }]
        }
        UseTree::Rename(rename) => {
            let mut path = prefix;
            if rename.ident != "self" {
                path.push(rename.ident.to_string());
            }
            vec![Import {
                path,
                alias: Some(rename.rename.to_string()),
                glob: false,
                reexport,
                line,
            }]
        }
    }
}
