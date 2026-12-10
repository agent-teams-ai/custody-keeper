use crate::conditions;
use crate::input::Input;
use crate::model::{Diagnostic, Import, Report, path_segments, use_imports};
use crate::observe::{Reference, record_resolution};
use crate::resolve::{Failure, Resolution, Resolver};
use proc_macro2::TokenStream;
use std::collections::BTreeSet;
use std::path::Path;
use syn::{
    Expr, Item, Lit, Meta, Pat, Token,
    parse::{Parse, ParseStream, Parser},
    punctuated::Punctuated,
    spanned::Spanned,
    visit::{self, Visit},
};

enum Node {
    Expr(Expr),
    Pattern(Pat),
    Type(syn::Type),
}

struct JsonValue(Vec<Node>);
impl Parse for JsonValue {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut nodes = Vec::new();
        if input.peek(syn::token::Brace) {
            let inner;
            syn::braced!(inner in input);
            while !inner.is_empty() {
                let _: syn::LitStr = inner.parse()?;
                inner.parse::<Token![:]>()?;
                nodes.extend(inner.parse::<JsonValue>()?.0);
                if !inner.is_empty() {
                    inner.parse::<Token![,]>()?;
                }
            }
        } else if input.peek(syn::token::Bracket) {
            let inner;
            syn::bracketed!(inner in input);
            while !inner.is_empty() {
                nodes.extend(inner.parse::<JsonValue>()?.0);
                if !inner.is_empty() {
                    inner.parse::<Token![,]>()?;
                }
            }
        } else if input.peek(syn::Ident) && input.fork().parse::<syn::Ident>()? == "null" {
            input.parse::<syn::Ident>()?;
        } else {
            nodes.push(Node::Expr(input.parse()?));
        }
        Ok(Self(nodes))
    }
}

fn expression_nodes(tokens: TokenStream) -> syn::Result<Vec<Node>> {
    Ok(Punctuated::<Expr, Token![,]>::parse_terminated
        .parse2(tokens)?
        .into_iter()
        .map(Node::Expr)
        .collect())
}

fn macro_nodes(name: &str, tokens: TokenStream) -> syn::Result<Vec<Node>> {
    match name {
        "json" => Ok(syn::parse2::<JsonValue>(tokens)?.0),
        "vec" => (|input: ParseStream<'_>| {
            if input.is_empty() {
                return Ok(Vec::new());
            }
            let mut nodes = vec![Node::Expr(input.parse()?)];
            if input.peek(Token![;]) {
                input.parse::<Token![;]>()?;
                nodes.push(Node::Expr(input.parse()?));
            } else {
                while !input.is_empty() {
                    input.parse::<Token![,]>()?;
                    if !input.is_empty() {
                        nodes.push(Node::Expr(input.parse()?));
                    }
                }
            }
            Ok(nodes)
        })
        .parse2(tokens),
        "matches" => (|input: ParseStream<'_>| {
            let expression = input.parse()?;
            input.parse::<Token![,]>()?;
            let pattern = input.call(Pat::parse_multi_with_leading_vert)?;
            let mut nodes = vec![Node::Expr(expression), Node::Pattern(pattern)];
            if input.peek(Token![if]) {
                input.parse::<Token![if]>()?;
                nodes.push(Node::Expr(input.parse()?));
            }
            if input.peek(Token![,]) {
                input.parse::<Token![,]>()?;
            }
            Ok(nodes)
        })
        .parse2(tokens),
        "offset_of" => (|input: ParseStream<'_>| {
            let ty = input.parse()?;
            input.parse::<Token![,]>()?;
            input.parse::<syn::Member>()?;
            while input.peek(Token![.]) {
                input.parse::<Token![.]>()?;
                input.parse::<syn::Member>()?;
            }
            if input.peek(Token![,]) {
                input.parse::<Token![,]>()?;
            }
            Ok(vec![Node::Type(ty)])
        })
        .parse2(tokens),
        _ => expression_nodes(tokens),
    }
}

#[derive(Default)]
struct Bindings(BTreeSet<String>);
impl<'ast> Visit<'ast> for Bindings {
    fn visit_pat_ident(&mut self, node: &'ast syn::PatIdent) {
        self.0.insert(node.ident.to_string());
        visit::visit_pat_ident(self, node);
    }
    fn visit_type_param(&mut self, node: &'ast syn::TypeParam) {
        self.0.insert(node.ident.to_string());
        visit::visit_type_param(self, node);
    }
    fn visit_const_param(&mut self, node: &'ast syn::ConstParam) {
        self.0.insert(node.ident.to_string());
        visit::visit_const_param(self, node);
    }
    fn visit_item_mod(&mut self, _: &'ast syn::ItemMod) {}
}

fn argument_attributes(argument: &syn::FnArg) -> &[syn::Attribute] {
    match argument {
        syn::FnArg::Receiver(value) => &value.attrs,
        syn::FnArg::Typed(value) => &value.attrs,
    }
}

fn prelude(name: &str) -> bool {
    matches!(
        name,
        "Self"
            | "self"
            | "bool"
            | "char"
            | "str"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "f32"
            | "f64"
            | "Option"
            | "Some"
            | "None"
            | "Result"
            | "Ok"
            | "Err"
            | "String"
            | "Vec"
            | "Box"
            | "Copy"
            | "Clone"
            | "Default"
            | "Drop"
            | "drop"
            | "Sized"
            | "Send"
            | "Sync"
            | "Unpin"
            | "From"
            | "Into"
            | "TryFrom"
            | "TryInto"
            | "ToString"
            | "ToOwned"
            | "AsRef"
            | "AsMut"
            | "Iterator"
            | "IntoIterator"
            | "ExactSizeIterator"
            | "DoubleEndedIterator"
            | "Extend"
            | "FromIterator"
            | "Eq"
            | "PartialEq"
            | "Ord"
            | "PartialOrd"
            | "Fn"
            | "FnMut"
            | "FnOnce"
    )
}

pub struct References<'a, 'r> {
    module: usize,
    resolver: &'a Resolver<'r>,
    input: &'a mut Input,
    report: &'a mut Report,
    mode: &'static str,
    reexport: bool,
    local: Vec<Import>,
    bindings: Vec<BTreeSet<String>>,
    generics: Vec<BTreeSet<String>>,
}

impl<'a, 'r> References<'a, 'r> {
    pub fn new(
        module: usize,
        resolver: &'a Resolver<'r>,
        input: &'a mut Input,
        report: &'a mut Report,
    ) -> Self {
        Self {
            module,
            resolver,
            input,
            report,
            mode: "type-only",
            reexport: false,
            local: Vec::new(),
            bindings: Vec::new(),
            generics: Vec::new(),
        }
    }
    fn error(&mut self, code: &str, line: usize, detail: impl Into<String>) {
        self.report.diagnostics.insert(Diagnostic {
            code: code.into(),
            path: self.resolver.modules[self.module].path.clone(),
            line,
            detail: detail.into(),
        });
    }
    fn active(&mut self, attributes: &[syn::Attribute]) -> bool {
        match conditions::enabled(attributes, self.resolver.modules[self.module].testing) {
            Ok(active) => active,
            Err(error) => {
                self.error(
                    "unsupported-cfg",
                    attributes.first().map_or(1, |a| a.span().start().line),
                    error,
                );
                false
            }
        }
    }
    pub fn observe_import(&mut self, import: &Import) {
        let resolved = self.resolver.import(self.module, import);
        let mode = if resolved
            .as_ref()
            .is_ok_and(|value| matches!(value.endpoint(), Resolution::Owned { value: true, .. }))
        {
            "runtime"
        } else {
            "type-only"
        };
        record_resolution(
            self.report,
            self.resolver,
            self.module,
            Reference {
                path: &import.path,
                line: import.line,
                kind: "use",
                mode,
                reexport: import.reexport,
            },
            resolved,
        );
    }
    fn reference(&mut self, path: &syn::Path) {
        let parts = path_segments(path);
        if parts.is_empty() {
            self.error("empty-path", path.span().start().line, "empty source path");
            return;
        }
        let result = self.resolver.path(self.module, &parts, &self.local);
        if result.as_ref().is_err_and(|error| error.is_missing())
            && (prelude(&parts[0])
                || (parts.len() == 1
                    && self
                        .bindings
                        .iter()
                        .rev()
                        .any(|names| names.contains(&parts[0])))
                || self
                    .generics
                    .iter()
                    .rev()
                    .any(|names| names.contains(&parts[0])))
        {
            return;
        }
        record_resolution(
            self.report,
            self.resolver,
            self.module,
            Reference {
                path: &parts,
                line: path.span().start().line,
                kind: "reference",
                mode: self.mode,
                reexport: self.reexport,
            },
            result.map_err(Failure::detail),
        );
    }
    fn macro_input(&mut self, node: &syn::Macro) {
        let name = node
            .path
            .segments
            .last()
            .map(|part| part.ident.to_string())
            .unwrap_or_default();
        self.report.macro_forms.insert(name.clone());
        if name == "cfg" {
            match syn::parse2::<Meta>(node.tokens.clone())
                .map_err(|e| e.to_string())
                .and_then(|m| conditions::predicate(&m, self.resolver.modules[self.module].testing))
            {
                Ok(_) => {}
                Err(error) => self.error("unsupported-cfg", node.span().start().line, error),
            }
            return;
        }
        if name == "env" || name == "include_str" {
            self.literal_macro(node, &name);
            return;
        }
        if name == "json" {
            if !matches!(self.resolver.path(self.module, &path_segments(&node.path), &self.local), Ok(Resolution::External(ref name)) if name == "serde_json")
            {
                self.error(
                    "unsupported-json-provider",
                    node.span().start().line,
                    "json macro must resolve to the locked serde_json dependency",
                );
                return;
            }
        } else if !matches!(
            name.as_str(),
            "format"
                | "assert_eq"
                | "assert_ne"
                | "assert"
                | "write"
                | "writeln"
                | "println"
                | "eprintln"
                | "unreachable"
                | "panic"
                | "vec"
                | "matches"
                | "addr_of"
                | "offset_of"
        ) {
            self.error("unsupported-macro", node.span().start().line, name);
            return;
        }
        match macro_nodes(&name, node.tokens.clone()) {
            Ok(nodes) => {
                self.bindings.push(BTreeSet::new());
                for value in nodes {
                    match value {
                        Node::Expr(expr) => self.visit_expr(&expr),
                        Node::Pattern(pattern) => {
                            self.visit_pat(&pattern);
                            self.bind_pattern(&pattern);
                        }
                        Node::Type(ty) => self.visit_type(&ty),
                    }
                }
                self.bindings.pop();
            }
            Err(error) => self.error(
                "unsupported-macro-input",
                node.span().start().line,
                format!("{name}: {error}"),
            ),
        }
    }
    fn literal_macro(&mut self, node: &syn::Macro, name: &str) {
        let literal = match syn::parse2::<syn::LitStr>(node.tokens.clone()) {
            Ok(value) => value.value(),
            Err(error) => {
                self.error(
                    "nonliteral-macro-input",
                    node.span().start().line,
                    error.to_string(),
                );
                return;
            }
        };
        if name == "env" {
            let package = &self.input.packages[self.resolver.modules[self.module].package];
            if literal == "CARGO_MANIFEST_DIR"
                || literal.strip_prefix("CARGO_BIN_EXE_").is_some_and(|name| {
                    package
                        .targets
                        .iter()
                        .any(|t| t.kind.contains(&"bin".to_string()) && t.name == name)
                })
            {
                return;
            }
            self.error(
                "unsupported-compiler-environment",
                node.span().start().line,
                literal,
            );
        } else {
            let source = &self.resolver.modules[self.module].path;
            let result = self.input.relative(
                &Path::new(source)
                    .parent()
                    .unwrap_or(Path::new(""))
                    .join(literal),
            );
            match result.and_then(|path| self.input.read(&path).map(|_| path)) {
                Ok(path) => {
                    self.report.assets.insert(path);
                }
                Err(error) => self.error(
                    "unresolved-include-asset",
                    node.span().start().line,
                    error.to_string(),
                ),
            }
        }
    }
    fn serde_attribute(&mut self, attribute: &syn::Attribute) {
        let parsed = attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        let Ok(values) = parsed else {
            self.error(
                "unsupported-serde-attribute",
                attribute.span().start().line,
                "unparsed serde attribute",
            );
            return;
        };
        for value in values {
            let name = value
                .path()
                .get_ident()
                .map(ToString::to_string)
                .unwrap_or_default();
            match name.as_str() {
                "rename"
                | "rename_all"
                | "tag"
                | "content"
                | "deny_unknown_fields"
                | "untagged"
                | "flatten"
                | "skip"
                | "skip_serializing"
                | "skip_deserializing" => {}
                "default" if matches!(value, Meta::Path(_)) => {}
                "default"
                | "skip_serializing_if"
                | "serialize_with"
                | "deserialize_with"
                | "with" => {
                    let Meta::NameValue(value) = value else {
                        self.error(
                            "unsupported-serde-reference",
                            attribute.span().start().line,
                            name,
                        );
                        continue;
                    };
                    let Expr::Lit(value) = value.value else {
                        self.error(
                            "unsupported-serde-reference",
                            attribute.span().start().line,
                            name,
                        );
                        continue;
                    };
                    let Lit::Str(value) = value.lit else {
                        self.error(
                            "unsupported-serde-reference",
                            attribute.span().start().line,
                            name,
                        );
                        continue;
                    };
                    match value.parse::<syn::Path>() {
                        Ok(path) => self.reference(&path),
                        Err(error) => self.error(
                            "unsupported-serde-reference",
                            attribute.span().start().line,
                            error.to_string(),
                        ),
                    }
                }
                _ => self.error(
                    "unsupported-serde-attribute",
                    attribute.span().start().line,
                    name,
                ),
            }
        }
    }
    fn bind_pattern(&mut self, pattern: &Pat) {
        let mut names = Bindings::default();
        names.visit_pat(pattern);
        if let Some(scope) = self.bindings.last_mut() {
            scope.extend(names.0);
        }
    }
}

impl<'ast> Visit<'ast> for References<'_, '_> {
    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        let attributes = match item {
            syn::ImplItem::Const(value) => &value.attrs,
            syn::ImplItem::Fn(value) => &value.attrs,
            syn::ImplItem::Type(value) => &value.attrs,
            _ => {
                self.error(
                    "unsupported-impl-item",
                    item.span().start().line,
                    "unsupported impl expansion",
                );
                return;
            }
        };
        if self.active(attributes) {
            visit::visit_impl_item(self, item);
        }
    }
    fn visit_trait_item(&mut self, item: &'ast syn::TraitItem) {
        let attributes = match item {
            syn::TraitItem::Const(value) => &value.attrs,
            syn::TraitItem::Fn(value) => &value.attrs,
            syn::TraitItem::Type(value) => &value.attrs,
            _ => {
                self.error(
                    "unsupported-trait-item",
                    item.span().start().line,
                    "unsupported trait expansion",
                );
                return;
            }
        };
        if self.active(attributes) {
            visit::visit_trait_item(self, item);
        }
    }
    fn visit_foreign_item(&mut self, item: &'ast syn::ForeignItem) {
        let attributes = match item {
            syn::ForeignItem::Fn(value) => &value.attrs,
            syn::ForeignItem::Static(value) => &value.attrs,
            _ => {
                self.error(
                    "unsupported-foreign-item",
                    item.span().start().line,
                    "unsupported foreign expansion",
                );
                return;
            }
        };
        if self.active(attributes) {
            visit::visit_foreign_item(self, item);
        }
    }
    fn visit_item(&mut self, item: &'ast Item) {
        if !self.active(conditions::item_attributes(item))
            || matches!(item, Item::Mod(_) | Item::Use(_))
        {
            return;
        }
        if matches!(
            item,
            Item::Verbatim(_) | Item::Macro(_) | Item::ExternCrate(_)
        ) {
            return;
        }
        let mut names = Bindings::default();
        let generics = match item {
            Item::Fn(value) => Some(&value.sig.generics),
            Item::Impl(value) => Some(&value.generics),
            Item::Struct(value) => Some(&value.generics),
            Item::Enum(value) => Some(&value.generics),
            Item::Trait(value) => Some(&value.generics),
            Item::Type(value) => Some(&value.generics),
            Item::Union(value) => Some(&value.generics),
            _ => None,
        };
        if let Some(generics) = generics {
            names.visit_generics(generics);
        }
        self.generics.push(names.0);
        let mut names = Bindings::default();
        if let Item::Fn(value) = item {
            for argument in &value.sig.inputs {
                if self.active(argument_attributes(argument)) {
                    names.visit_fn_arg(argument);
                }
            }
        }
        self.bindings.push(names.0);
        let previous_reexport = self.reexport;
        self.reexport = matches!(item, Item::Type(value)
            if !matches!(value.vis, syn::Visibility::Inherited)
            && self.resolver.modules[self.module].type_aliases.contains_key(&value.ident.to_string()));
        visit::visit_item(self, item);
        self.reexport = previous_reexport;
        self.bindings.pop();
        self.generics.pop();
    }
    fn visit_block(&mut self, block: &'ast syn::Block) {
        let length = self.local.len();
        self.bindings.push(BTreeSet::new());
        let mut aliases = BTreeSet::new();
        for statement in &block.stmts {
            if let syn::Stmt::Item(Item::Use(value)) = statement {
                if self.active(&value.attrs) {
                    let imports =
                        use_imports(&value.tree, Vec::new(), false, value.span().start().line);
                    for import in &imports {
                        if let Some(alias) = &import.alias
                            && !aliases.insert(alias.clone())
                        {
                            self.error("ambiguous-local-alias", import.line, alias.clone());
                        }
                    }
                    self.local.extend(imports);
                }
            } else if let syn::Stmt::Item(item) = statement
                && self.active(conditions::item_attributes(item))
            {
                let name = match item {
                    Item::Fn(value) => Some(&value.sig.ident),
                    Item::Const(value) => Some(&value.ident),
                    Item::Static(value) => Some(&value.ident),
                    Item::Struct(value) => Some(&value.ident),
                    Item::Enum(value) => Some(&value.ident),
                    Item::Type(value) => Some(&value.ident),
                    Item::Union(value) => Some(&value.ident),
                    _ => None,
                };
                if let Some(name) = name {
                    self.bindings
                        .last_mut()
                        .expect("block scope")
                        .insert(name.to_string());
                }
            }
        }
        for index in length..self.local.len() {
            self.observe_import(&self.local[index].clone());
        }
        visit::visit_block(self, block);
        self.local.truncate(length);
        self.bindings.pop();
    }
    fn visit_expr(&mut self, expr: &'ast Expr) {
        if !self.active(conditions::expr_attributes(expr)) {
            return;
        }
        if matches!(expr, Expr::Verbatim(_)) {
            self.error(
                "unsupported-expression",
                expr.span().start().line,
                "verbatim Rust expression",
            );
            return;
        }
        let before = self.mode;
        self.mode = "runtime";
        visit::visit_expr(self, expr);
        self.mode = before;
    }
    fn visit_type(&mut self, ty: &'ast syn::Type) {
        if matches!(ty, syn::Type::Verbatim(_)) {
            self.error(
                "unsupported-type",
                ty.span().start().line,
                "verbatim Rust type",
            );
            return;
        }
        let before = self.mode;
        self.mode = "type-only";
        visit::visit_type(self, ty);
        self.mode = before;
    }
    fn visit_pat(&mut self, pattern: &'ast Pat) {
        if matches!(pattern, Pat::Verbatim(_)) {
            self.error(
                "unsupported-pattern",
                pattern.span().start().line,
                "verbatim Rust pattern",
            );
            return;
        }
        visit::visit_pat(self, pattern);
    }
    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.reference(path);
        visit::visit_path(self, path);
    }
    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        self.macro_input(node);
    }
    fn visit_field(&mut self, node: &'ast syn::Field) {
        if self.active(&node.attrs) {
            visit::visit_field(self, node);
        }
    }
    fn visit_field_value(&mut self, node: &'ast syn::FieldValue) {
        if self.active(&node.attrs) {
            visit::visit_field_value(self, node);
        }
    }
    fn visit_field_pat(&mut self, node: &'ast syn::FieldPat) {
        if self.active(&node.attrs) {
            visit::visit_field_pat(self, node);
        }
    }
    fn visit_stmt_macro(&mut self, node: &'ast syn::StmtMacro) {
        if self.active(&node.attrs) {
            visit::visit_stmt_macro(self, node);
        }
    }
    fn visit_fn_arg(&mut self, node: &'ast syn::FnArg) {
        if self.active(argument_attributes(node)) {
            visit::visit_fn_arg(self, node);
        }
    }
    fn visit_variant(&mut self, node: &'ast syn::Variant) {
        if self.active(&node.attrs) {
            visit::visit_variant(self, node);
        }
    }
    fn visit_local(&mut self, node: &'ast syn::Local) {
        if !self.active(&node.attrs) {
            return;
        }
        visit::visit_local(self, node);
        self.bind_pattern(&node.pat);
    }
    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        if !self.active(&node.attrs) {
            return;
        }
        let mut names = Bindings::default();
        for argument in &node.sig.inputs {
            if self.active(argument_attributes(argument)) {
                names.visit_fn_arg(argument);
            }
        }
        self.bindings.push(names.0);
        let mut names = Bindings::default();
        names.visit_generics(&node.sig.generics);
        self.generics.push(names.0);
        visit::visit_impl_item_fn(self, node);
        self.generics.pop();
        self.bindings.pop();
    }
    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        self.bindings.push(BTreeSet::new());
        for pattern in &node.inputs {
            self.bind_pattern(pattern);
        }
        visit::visit_expr_closure(self, node);
        self.bindings.pop();
    }
    fn visit_expr_if(&mut self, node: &'ast syn::ExprIf) {
        self.bindings.push(BTreeSet::new());
        self.visit_expr(&node.cond);
        self.visit_block(&node.then_branch);
        self.bindings.pop();
        if let Some((_, branch)) = &node.else_branch {
            self.visit_expr(branch);
        }
    }
    fn visit_expr_while(&mut self, node: &'ast syn::ExprWhile) {
        self.bindings.push(BTreeSet::new());
        self.visit_expr(&node.cond);
        self.visit_block(&node.body);
        self.bindings.pop();
    }
    fn visit_expr_let(&mut self, node: &'ast syn::ExprLet) {
        self.visit_expr(&node.expr);
        self.visit_pat(&node.pat);
        self.bind_pattern(&node.pat);
    }
    fn visit_expr_for_loop(&mut self, node: &'ast syn::ExprForLoop) {
        self.visit_expr(&node.expr);
        self.visit_pat(&node.pat);
        self.bindings.push(BTreeSet::new());
        self.bind_pattern(&node.pat);
        self.visit_block(&node.body);
        self.bindings.pop();
    }
    fn visit_arm(&mut self, node: &'ast syn::Arm) {
        if !self.active(&node.attrs) {
            return;
        }
        self.bindings.push(BTreeSet::new());
        self.visit_pat(&node.pat);
        self.bind_pattern(&node.pat);
        self.visit_expr(&node.body);
        self.bindings.pop();
    }
    fn visit_pat_guard(&mut self, node: &'ast syn::PatGuard) {
        self.visit_pat(&node.pat);
        self.bind_pattern(&node.pat);
        self.visit_expr(&node.guard);
    }
    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        let name = attribute
            .path()
            .get_ident()
            .map(ToString::to_string)
            .unwrap_or_default();
        if name == "cfg" {
            self.active(std::slice::from_ref(attribute));
            return;
        }
        if name == "serde" {
            self.serde_attribute(attribute);
            return;
        }
        if name == "derive" {
            let Ok(paths) =
                attribute.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)
            else {
                self.error(
                    "unsupported-derive",
                    attribute.span().start().line,
                    "unparsed derive list",
                );
                return;
            };
            for path in paths {
                let name = path
                    .segments
                    .last()
                    .map(|p| p.ident.to_string())
                    .unwrap_or_default();
                if matches!(
                    name.as_str(),
                    "Clone"
                        | "Copy"
                        | "Debug"
                        | "Default"
                        | "Eq"
                        | "PartialEq"
                        | "Ord"
                        | "PartialOrd"
                        | "Hash"
                ) {
                    continue;
                }
                if matches!(name.as_str(), "Serialize" | "Deserialize")
                    && matches!(self.resolver.path(self.module, &path_segments(&path), &self.local), Ok(Resolution::External(ref package)) if package == "serde")
                {
                    continue;
                }
                self.error("unsupported-derive", attribute.span().start().line, name);
            }
        } else if !matches!(
            name.as_str(),
            "cfg"
                | "doc"
                | "test"
                | "ignore"
                | "repr"
                | "link"
                | "link_name"
                | "allow"
                | "default"
                | "path"
        ) {
            self.error("unsupported-attribute", attribute.span().start().line, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn json_macro_keeps_value_paths_and_rejects_unknown_keys() {
        let nodes = macro_nodes(
            "json",
            quote::quote!({"value": crate::keeper::run(), "array": [null, Some(1)]}),
        )
        .unwrap();
        assert_eq!(nodes.len(), 2);
        assert!(macro_nodes("json", quote::quote!({unknown_key: 1})).is_err());
    }
    #[test]
    fn vector_repetition_and_match_patterns_are_parsed() {
        assert_eq!(
            macro_nodes("vec", quote::quote!(crate::VALUE; 3))
                .unwrap()
                .len(),
            2
        );
        assert!(macro_nodes("matches", quote::quote!(value, Some(item) if item > 1)).is_ok());
        assert!(macro_nodes("matches", quote::quote!(value, @ invalid)).is_err());
    }
}
