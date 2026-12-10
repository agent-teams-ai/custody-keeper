use crate::conditions;
use crate::input::{Error, Input};
use crate::model::{
    ContextFact, ContextKind, Diagnostic, Edge, External, Module, ModuleFact, Report,
    path_segments, use_imports,
};
use crate::resolve::{Resolution, Resolver};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use syn::{Item, Visibility, spanned::Spanned, visit::Visit};

pub struct State {
    pub input: Input,
    pub modules: Vec<Module>,
    pub libraries: BTreeMap<usize, usize>,
    pub report: Report,
    parsed: BTreeMap<String, syn::File>,
}

struct ModuleInput {
    package: usize,
    context: String,
    logical: Vec<String>,
    path: String,
    parent: Option<usize>,
    items: Option<Vec<Item>>,
    active: bool,
    testing: bool,
    directory: PathBuf,
    ancestry: Vec<String>,
}

impl State {
    fn diagnostic(&mut self, code: &str, path: &str, line: usize, detail: impl Into<String>) {
        self.report.diagnostics.insert(Diagnostic {
            code: code.into(),
            path: path.into(),
            line,
            detail: detail.into(),
        });
    }

    fn read_module(&mut self, selected: ModuleInput) -> Result<usize, Error> {
        let ModuleInput {
            package,
            context,
            logical,
            path,
            parent,
            items,
            active,
            testing,
            directory,
            ancestry,
        } = selected;
        if self.modules.len() >= 2048 || ancestry.len() > 64 {
            return Err("module context limit".into());
        }
        let inline = items.is_some();
        if !inline && ancestry.contains(&path) {
            return Err(format!("cyclic module source: {path}").into());
        }
        let (items, attributes) = if let Some(items) = items {
            (items, Vec::new())
        } else {
            if !self.parsed.contains_key(&path) {
                let source = self.input.read(&path)?;
                self.parsed.insert(path.clone(), syn::parse_file(&source)?);
            }
            let parsed = &self.parsed[&path];
            (parsed.items.clone(), parsed.attrs.clone())
        };
        let active = match conditions::enabled(&attributes, testing) {
            Ok(selected) => active && selected,
            Err(error) => {
                self.diagnostic("unsupported-cfg", &path, 1, error);
                false
            }
        };
        let index = self.modules.len();
        let context_kind = if testing {
            ContextKind::Test
        } else {
            ContextKind::Production
        };
        self.modules.push(Module {
            package,
            context: context.clone(),
            context_kind,
            logical_path: logical.join("::"),
            path: path.clone(),
            parent,
            children: BTreeMap::new(),
            symbols: BTreeMap::new(),
            associated: BTreeMap::new(),
            type_aliases: BTreeMap::new(),
            imports: Vec::new(),
            items: items.clone(),
            active,
            testing,
        });
        self.report.modules.push(ModuleFact {
            context: context.clone(),
            context_kind,
            logical_path: logical.join("::"),
            path: path.clone(),
            active,
            inline,
        });
        for item in &items {
            let selected = match conditions::enabled(conditions::item_attributes(item), testing) {
                Ok(selected) => active && selected,
                Err(error) => {
                    self.diagnostic("unsupported-cfg", &path, item.span().start().line, error);
                    false
                }
            };
            if let Item::Mod(child) = item {
                let mut child_logical = logical.clone();
                child_logical.push(child.ident.to_string());
                let child_path = if child.content.is_some() {
                    path.clone()
                } else {
                    self.module_path(&path, &directory, inline, child)?
                };
                let mut ancestry = ancestry.to_vec();
                if !inline {
                    ancestry.push(path.clone());
                }
                let child_directory = if child.content.is_some() {
                    directory.join(child.ident.to_string())
                } else {
                    let file = self.input.root.join(&child_path);
                    let mut directory = file.parent().ok_or("module parent missing")?.to_path_buf();
                    if file.file_name().is_some_and(|name| name != "mod.rs") {
                        directory.push(file.file_stem().ok_or("module stem missing")?);
                    }
                    directory
                };
                let child_index = self.read_module(ModuleInput {
                    package,
                    context: context.clone(),
                    logical: child_logical,
                    path: child_path.clone(),
                    parent: Some(index),
                    items: child.content.as_ref().map(|(_, items)| items.clone()),
                    active: selected,
                    testing,
                    directory: child_directory,
                    ancestry,
                })?;
                if selected {
                    if self.modules[index]
                        .children
                        .insert(child.ident.to_string(), child_index)
                        .is_some()
                    {
                        self.diagnostic(
                            "ambiguous-module",
                            &path,
                            child.span().start().line,
                            child.ident.to_string(),
                        );
                    }
                    self.report.edges.insert(Edge {
                        from: path.clone(),
                        to: child_path.clone(),
                        line: child.span().start().line,
                        kind: "module-declaration".into(),
                        mode: "type-only".into(),
                        context: context.clone(),
                        context_kind,
                        logical_path: logical.join("::"),
                        reexport: false,
                        reference: child.ident.to_string(),
                        definition: Some(child_path),
                        external_package: None,
                        via: Vec::new(),
                    });
                }
                continue;
            }
            if !selected {
                continue;
            }
            let symbol = match item {
                Item::Const(x) => Some((&x.ident, true)),
                Item::Static(x) => Some((&x.ident, true)),
                Item::Fn(x) => Some((&x.sig.ident, true)),
                Item::Struct(x) => Some((&x.ident, false)),
                Item::Enum(x) => Some((&x.ident, false)),
                Item::Type(x) => Some((&x.ident, false)),
                Item::Union(x) => Some((&x.ident, false)),
                Item::Trait(x) => Some((&x.ident, false)),
                Item::TraitAlias(x) => Some((&x.ident, false)),
                _ => None,
            };
            if let Some((name, value)) = symbol {
                self.modules[index].symbols.insert(name.to_string(), value);
            }
            self.associated_items(index, item, testing);
            match item {
                Item::Type(value) if value.generics.params.is_empty() => {
                    if let syn::Type::Path(target) = &*value.ty
                        && target.qself.is_none()
                        && target
                            .path
                            .segments
                            .iter()
                            .all(|segment| matches!(segment.arguments, syn::PathArguments::None))
                    {
                        self.modules[index]
                            .type_aliases
                            .insert(value.ident.to_string(), path_segments(&target.path));
                    }
                }
                Item::Use(value) => self.modules[index].imports.extend(use_imports(
                    &value.tree,
                    Vec::new(),
                    !matches!(value.vis, Visibility::Inherited),
                    value.span().start().line,
                )),
                Item::ForeignMod(value) => {
                    for item in &value.items {
                        let attributes: &[syn::Attribute] = match item {
                            syn::ForeignItem::Fn(value) => &value.attrs,
                            syn::ForeignItem::Static(value) => &value.attrs,
                            _ => &[],
                        };
                        match conditions::enabled(attributes, testing) {
                            Ok(true) => {}
                            Ok(false) => continue,
                            Err(error) => {
                                self.diagnostic(
                                    "unsupported-cfg",
                                    &path,
                                    item.span().start().line,
                                    error,
                                );
                                continue;
                            }
                        }
                        match item {
                            syn::ForeignItem::Fn(function) => {
                                self.modules[index]
                                    .symbols
                                    .insert(function.sig.ident.to_string(), true);
                            }
                            syn::ForeignItem::Static(value) => {
                                self.modules[index]
                                    .symbols
                                    .insert(value.ident.to_string(), true);
                            }
                            _ => self.diagnostic(
                                "unsupported-foreign-item",
                                &path,
                                item.span().start().line,
                                "foreign item requires an observer",
                            ),
                        }
                    }
                }
                Item::Macro(_) | Item::Verbatim(_) | Item::ExternCrate(_) => self.diagnostic(
                    "unsupported-item-expansion",
                    &path,
                    item.span().start().line,
                    "item macros, extern crate and verbatim source require explicit handling",
                ),
                _ => {}
            }
        }
        Ok(index)
    }

    fn associated_items(&mut self, module: usize, item: &Item, testing: bool) {
        let (owner, names) = match item {
            Item::Enum(value) => (
                Some(value.ident.to_string()),
                value
                    .variants
                    .iter()
                    .filter(|v| conditions::enabled(&v.attrs, testing) == Ok(true))
                    .map(|v| (v.ident.to_string(), true))
                    .collect::<Vec<_>>(),
            ),
            Item::Impl(value) => {
                let owner = if let syn::Type::Path(path) = &*value.self_ty {
                    path.path.get_ident().map(ToString::to_string)
                } else {
                    None
                };
                let names = value
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        syn::ImplItem::Fn(value)
                            if conditions::enabled(&value.attrs, testing) == Ok(true) =>
                        {
                            Some((value.sig.ident.to_string(), true))
                        }
                        syn::ImplItem::Const(value)
                            if conditions::enabled(&value.attrs, testing) == Ok(true) =>
                        {
                            Some((value.ident.to_string(), true))
                        }
                        syn::ImplItem::Type(value)
                            if conditions::enabled(&value.attrs, testing) == Ok(true) =>
                        {
                            Some((value.ident.to_string(), false))
                        }
                        _ => None,
                    })
                    .collect();
                (owner, names)
            }
            _ => (None, Vec::new()),
        };
        if let Some(owner) = owner {
            self.modules[module]
                .associated
                .entry(owner)
                .or_default()
                .extend(names);
        }
        let owner = match item {
            Item::Struct(value) => Some(value.ident.to_string()),
            Item::Enum(value) => Some(value.ident.to_string()),
            _ => None,
        };
        if let Some(owner) = owner {
            for attribute in conditions::item_attributes(item)
                .iter()
                .filter(|a| a.path().is_ident("derive"))
            {
                if let Ok(paths) = attribute.parse_args_with(
                    syn::punctuated::Punctuated::<syn::Path, syn::Token![,]>::parse_terminated,
                ) {
                    for path in paths {
                        let method = match path.get_ident().map(ToString::to_string).as_deref() {
                            Some("Default") => Some("default"),
                            Some("Clone") => Some("clone"),
                            Some("Serialize") => Some("serialize"),
                            Some("Deserialize") => Some("deserialize"),
                            _ => None,
                        };
                        if let Some(method) = method {
                            self.modules[module]
                                .associated
                                .entry(owner.clone())
                                .or_default()
                                .insert(method.into(), true);
                        }
                    }
                }
            }
        }
    }

    fn module_path(
        &self,
        owner: &str,
        directory: &Path,
        inline: bool,
        child: &syn::ItemMod,
    ) -> Result<String, Error> {
        let parent = self
            .input
            .root
            .join(owner)
            .parent()
            .ok_or("module parent missing")?
            .to_path_buf();
        let attributes: Vec<_> = child
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident("path"))
            .collect();
        if attributes.len() > 1 {
            return Err("duplicate module path attributes".into());
        }
        if let Some(attribute) = attributes.first() {
            let syn::Meta::NameValue(value) = &attribute.meta else {
                return Err("module path must be literal".into());
            };
            let syn::Expr::Lit(value) = &value.value else {
                return Err("module path must be literal".into());
            };
            let syn::Lit::Str(value) = &value.lit else {
                return Err("module path must be a string".into());
            };
            if inline {
                return Err(
                    "path attribute inside an inline module requires an explicit directory mapping"
                        .into(),
                );
            }
            return self.input.relative(&parent.join(value.value()));
        }
        let candidates = [
            directory.join(format!("{}.rs", child.ident)),
            directory.join(child.ident.to_string()).join("mod.rs"),
        ];
        let found: Vec<_> = candidates.iter().filter(|path| path.exists()).collect();
        if found.len() != 1 {
            return Err(format!("missing or ambiguous module {} in {owner}", child.ident).into());
        }
        self.input.relative(found[0])
    }
}

pub fn observe(input: Input) -> Result<Report, Error> {
    let report = Report {
        schema: "keeper-rust-source-facts-v2",
        source_profile: "linux-x86_64-debug-all-targets-v1",
        scope: "two-existing-native-roots-only",
        compiler: input.compiler.clone(),
        parser: "syn@3.0.3",
        complete: false,
        repository_admission: false,
        snapshots: BTreeMap::new(),
        source_files: input.sources.clone(),
        contexts: BTreeMap::new(),
        modules: Vec::new(),
        edges: BTreeSet::new(),
        external_references: BTreeSet::new(),
        assets: BTreeSet::new(),
        macro_forms: BTreeSet::new(),
        diagnostics: BTreeSet::new(),
    };
    let mut state = State {
        input,
        modules: Vec::new(),
        libraries: BTreeMap::new(),
        report,
        parsed: BTreeMap::new(),
    };
    for package in 0..state.input.packages.len() {
        let selected = state.input.packages[package].clone();
        if !selected.features.is_empty() {
            state.diagnostic(
                "unsupported-cargo-features",
                &state.input.relative(&selected.manifest_path)?,
                1,
                "nonempty feature selection needs a resolved feature adapter",
            );
        }
        for target in selected.targets {
            if target.kind.len() != 1 || !matches!(target.kind[0].as_str(), "lib" | "bin" | "test")
            {
                state.diagnostic(
                    "unsupported-cargo-target",
                    &state.input.relative(&target.src_path)?,
                    1,
                    target.kind.join(","),
                );
                continue;
            }
            let path = state.input.relative(&target.src_path)?;
            for testing in if target.kind.contains(&"test".to_string()) {
                vec![true]
            } else {
                vec![false, true]
            } {
                let context = format!(
                    "{}:{}:{}:test={testing}",
                    selected.name,
                    target.name,
                    target.kind.join(",")
                );
                let kind = if testing {
                    ContextKind::Test
                } else {
                    ContextKind::Production
                };
                if state
                    .report
                    .contexts
                    .insert(
                        context.clone(),
                        ContextFact {
                            package: state.input.relative(&selected.manifest_path)?,
                            target: target.name.clone(),
                            target_kind: target.kind[0].clone(),
                            source: path.clone(),
                            kind,
                        },
                    )
                    .is_some()
                {
                    return Err("duplicate Cargo context identity".into());
                }
                let index = state.read_module(ModuleInput {
                    package,
                    context,
                    logical: Vec::new(),
                    path: path.clone(),
                    parent: None,
                    items: None,
                    active: true,
                    testing,
                    directory: target
                        .src_path
                        .parent()
                        .ok_or("target directory missing")?
                        .to_path_buf(),
                    ancestry: Vec::new(),
                })?;
                if target.kind.contains(&"lib".to_string()) && !testing {
                    state.libraries.insert(package, index);
                }
            }
        }
    }
    let seen: BTreeSet<_> = state
        .modules
        .iter()
        .map(|module| module.path.clone())
        .collect();
    for path in state.input.sources.clone().difference(&seen) {
        state.diagnostic(
            "unaccounted-source",
            path,
            1,
            "no declared Cargo target/module context observes this Rust source",
        );
    }
    let packages = state.input.packages.clone();
    let resolver = Resolver {
        modules: &state.modules,
        packages: &packages,
        libraries: &state.libraries,
    };
    for (index, module) in state
        .modules
        .iter()
        .enumerate()
        .filter(|(_, module)| module.active)
    {
        let mut visitor =
            crate::macros::References::new(index, &resolver, &mut state.input, &mut state.report);
        for import in &module.imports {
            visitor.observe_import(import);
        }
        for item in &module.items {
            visitor.visit_item(item);
        }
    }
    state.input.verify()?;
    state.report.snapshots = state.input.snapshots;
    state.report.complete = state.report.diagnostics.is_empty()
        && !state.report.source_files.is_empty()
        && !state.report.edges.is_empty();
    Ok(state.report)
}

pub struct Reference<'a> {
    pub path: &'a [String],
    pub line: usize,
    pub kind: &'a str,
    pub mode: &'a str,
    pub reexport: bool,
}

pub fn record_resolution(
    report: &mut Report,
    resolver: &Resolver<'_>,
    module: usize,
    reference: Reference<'_>,
    result: Result<Resolution, String>,
) {
    let source = &resolver.modules[module];
    let Reference {
        path,
        line,
        kind,
        mode,
        reexport,
    } = reference;
    match result {
        Ok(resolved) => {
            let via = resolved.surfaces(resolver.modules);
            let (definition, external_package) = match resolved.endpoint() {
                Resolution::Owned { module, .. } | Resolution::Module(module) => {
                    (Some(resolver.modules[*module].path.clone()), None)
                }
                Resolution::External(package) => (None, Some(package.clone())),
                Resolution::Via { .. } => unreachable!("endpoint removes surface hops"),
            };
            let target = via
                .first()
                .map(|surface| surface.path.clone())
                .or_else(|| definition.clone());
            if let Some(target) = target
                && target != source.path
            {
                report.edges.insert(Edge {
                    from: source.path.clone(),
                    to: target,
                    line,
                    kind: kind.into(),
                    mode: mode.into(),
                    context: source.context.clone(),
                    context_kind: source.context_kind,
                    logical_path: source.logical_path.clone(),
                    reexport,
                    reference: path.join("::"),
                    definition,
                    external_package: external_package.clone(),
                    via,
                });
            }
            if let Some(package) = external_package {
                report.external_references.insert(External {
                    from: source.path.clone(),
                    line,
                    package,
                    reference: path.join("::"),
                    context: source.context.clone(),
                    context_kind: source.context_kind,
                    logical_path: source.logical_path.clone(),
                });
            }
        }
        Err(detail) => {
            report.diagnostics.insert(Diagnostic {
                code: "unresolved-reference".into(),
                path: source.path.clone(),
                line,
                detail,
            });
        }
    }
}
