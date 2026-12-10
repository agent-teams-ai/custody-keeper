use crate::input::Package;
use crate::model::{Import, Module, Surface};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Resolution {
    Module(usize),
    Owned {
        module: usize,
        value: bool,
        symbol: String,
    },
    External(String),
    Via {
        module: usize,
        symbol: String,
        kind: &'static str,
        target: Box<Resolution>,
    },
}

impl Resolution {
    pub fn endpoint(&self) -> &Self {
        match self {
            Self::Via { target, .. } => target.endpoint(),
            _ => self,
        }
    }

    pub fn surfaces(&self, modules: &[Module]) -> Vec<Surface> {
        let mut result = Vec::new();
        let mut current = self;
        while let Self::Via {
            module,
            symbol,
            kind,
            target,
        } = current
        {
            result.push(Surface {
                path: modules[*module].path.clone(),
                symbol: symbol.clone(),
                kind: (*kind).into(),
            });
            current = target;
        }
        result
    }
}

pub enum Failure {
    Missing(String),
    Refused(String),
}

impl From<String> for Failure {
    fn from(detail: String) -> Self {
        Self::Refused(detail)
    }
}
impl From<&str> for Failure {
    fn from(detail: &str) -> Self {
        Self::Refused(detail.into())
    }
}
impl Failure {
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing(_))
    }
    pub fn detail(self) -> String {
        match self {
            Self::Missing(detail) | Self::Refused(detail) => detail,
        }
    }
}

pub struct Resolver<'a> {
    pub modules: &'a [Module],
    pub packages: &'a [Package],
    pub libraries: &'a BTreeMap<usize, usize>,
}

impl Resolver<'_> {
    pub fn path(
        &self,
        module: usize,
        path: &[String],
        local: &[Import],
    ) -> Result<Resolution, Failure> {
        self.resolve(module, path, local, &mut BTreeSet::new(), None)
    }

    fn resolve(
        &self,
        module: usize,
        path: &[String],
        local: &[Import],
        visited: &mut BTreeSet<(usize, Vec<String>)>,
        ignored: Option<(usize, &Import)>,
    ) -> Result<Resolution, Failure> {
        if path.is_empty() {
            return Ok(Resolution::Module(module));
        }
        if visited.len() > 64 || !visited.insert((module, path.to_vec())) {
            return Err("cyclic or excessive import resolution".into());
        }
        let result = self.resolve_inner(module, path, local, visited, ignored);
        visited.remove(&(module, path.to_vec()));
        result
    }

    fn descend(
        &self,
        resolved: Resolution,
        rest: &[String],
        visited: &mut BTreeSet<(usize, Vec<String>)>,
    ) -> Result<Resolution, Failure> {
        match resolved {
            Resolution::External(_) => Ok(resolved),
            Resolution::Via {
                module,
                symbol,
                kind,
                target,
            } => Ok(Resolution::Via {
                module,
                symbol,
                kind,
                target: Box::new(self.descend(*target, rest, visited)?),
            }),
            Resolution::Owned {
                module,
                value,
                ref symbol,
            } => {
                if let Some(path) = self.modules[module].type_aliases.get(symbol) {
                    let target = self.resolve(module, path, &[], visited, None)?;
                    if matches!(target.endpoint(), Resolution::Module(_)) {
                        return Err("type alias target is a module".into());
                    }
                    return Ok(Resolution::Via {
                        module,
                        symbol: symbol.clone(),
                        kind: "type-alias",
                        target: Box::new(self.descend(target, rest, visited)?),
                    });
                }
                if rest.is_empty() {
                    Ok(Resolution::Owned {
                        module,
                        value,
                        symbol: symbol.clone(),
                    })
                } else if rest.len() == 1
                    && let Some(value) = self.modules[module]
                        .associated
                        .get(symbol)
                        .and_then(|names| names.get(&rest[0]))
                {
                    Ok(Resolution::Owned {
                        module,
                        value: *value,
                        symbol: format!("{symbol}::{}", rest[0]),
                    })
                } else {
                    Err(format!(
                        "unsupported owned associated reference: {symbol}::{}",
                        rest.join("::")
                    )
                    .into())
                }
            }
            Resolution::Module(module) => self.resolve(module, rest, &[], visited, None),
        }
    }

    fn resolve_inner(
        &self,
        module: usize,
        path: &[String],
        local: &[Import],
        visited: &mut BTreeSet<(usize, Vec<String>)>,
        ignored: Option<(usize, &Import)>,
    ) -> Result<Resolution, Failure> {
        let current = &self.modules[module];
        let first = path[0].as_str();
        let rest = &path[1..];
        if let Some(import) = local
            .iter()
            .rev()
            .find(|import| !import.glob && import.alias.as_deref() == Some(first))
        {
            return self.descend(self.import_target(module, import, visited)?, rest, visited);
        }
        if first == "self" {
            return self.resolve(module, rest, &[], visited, ignored);
        }
        if first == "super" {
            return self.resolve(
                current.parent.ok_or("super escapes crate root")?,
                rest,
                &[],
                visited,
                ignored,
            );
        }
        if first == "crate" {
            let mut root = module;
            while let Some(parent) = self.modules[root].parent {
                root = parent;
            }
            return self.resolve(root, rest, &[], visited, ignored);
        }
        if let Some(child) = current.children.get(first) {
            return self.resolve(*child, rest, &[], visited, ignored);
        }
        if let Some(value) = current.symbols.get(first) {
            return self.descend(
                Resolution::Owned {
                    module,
                    value: *value,
                    symbol: first.into(),
                },
                rest,
                visited,
            );
        }
        let imports: Vec<_> = current
            .imports
            .iter()
            .filter(|candidate| {
                !ignored.is_some_and(|(owner, ignored)| {
                    owner == module
                        && candidate.path == ignored.path
                        && candidate.alias == ignored.alias
                        && candidate.glob == ignored.glob
                })
            })
            .collect();
        let explicit: Vec<_> = imports
            .iter()
            .filter(|import| !import.glob && import.alias.as_deref() == Some(first))
            .collect();
        if explicit.len() > 1 {
            return Err(format!("ambiguous explicit alias: {first}").into());
        }
        if let Some(import) = explicit.first() {
            // A self-named import is resolved in the parent/extern namespace,
            // not by following its own binding indefinitely.
            let target = self.import_target(module, import, visited)?;
            let target = self.descend(target, rest, visited)?;
            return Ok(if import.reexport {
                Resolution::Via {
                    module,
                    symbol: first.into(),
                    kind: "reexport",
                    target: Box::new(target),
                }
            } else {
                target
            });
        }
        if matches!(first, "std" | "core" | "alloc") {
            return Ok(Resolution::External(first.into()));
        }
        let package = &self.packages[current.package];
        if package.name.replace('-', "_") == first
            && let Some(library) = self.libraries.get(&current.package)
        {
            return self.resolve(*library, rest, &[], visited, ignored);
        }
        let mut dependencies = Vec::new();
        for dependency in package.dependencies.iter().filter(|dependency| {
            dependency
                .rename
                .as_ref()
                .unwrap_or(&dependency.name)
                .replace('-', "_")
                == first
        }) {
            if dependency.optional {
                return Err(
                    format!("optional dependency requires resolved features: {first}").into(),
                );
            }
            if dependency
                .kind
                .as_deref()
                .is_some_and(|kind| kind != "dev" || !current.testing)
            {
                continue;
            }
            if let Some(target) = &dependency.target {
                let meta = syn::parse_str::<syn::Meta>(target)
                    .map_err(|_| format!("unsupported dependency target: {target}"))?;
                let syn::Meta::List(list) = meta else {
                    return Err(format!("unsupported dependency target: {target}").into());
                };
                if !list.path.is_ident("cfg") {
                    return Err(format!("unsupported dependency target: {target}").into());
                }
                if !crate::conditions::predicate(
                    &list.parse_args::<syn::Meta>().map_err(|e| e.to_string())?,
                    current.testing,
                )? {
                    continue;
                }
            }
            dependencies.push(dependency);
        }
        if dependencies.len() > 1 {
            return Err(format!("ambiguous dependency context: {first}").into());
        }
        if let Some(dependency) = dependencies.first() {
            if let Some(path) = &dependency.path {
                let manifest = path.join("Cargo.toml");
                let index = self
                    .packages
                    .iter()
                    .position(|candidate| candidate.manifest_path == manifest)
                    .ok_or("unobserved local Cargo dependency")?;
                return self.resolve(
                    *self
                        .libraries
                        .get(&index)
                        .ok_or("local dependency has no observed library target")?,
                    rest,
                    &[],
                    visited,
                    ignored,
                );
            }
            return Ok(Resolution::External(dependency.name.clone()));
        }
        let mut candidates = BTreeSet::new();
        for import in local
            .iter()
            .chain(current.imports.iter())
            .filter(|import| import.glob)
        {
            let target = self.import_target(module, import, visited)?;
            if matches!(target.endpoint(), Resolution::External(_)) {
                return Err("external glob exports are unobserved".into());
            }
            match self.descend(target, path, visited) {
                Ok(candidate) => {
                    candidates.insert(candidate);
                }
                Err(Failure::Missing(_)) => {}
                Err(error) => return Err(error),
            }
        }
        if candidates.len() == 1 {
            return Ok(candidates.into_iter().next().expect("one candidate"));
        }
        if candidates.len() > 1 {
            return Err(format!("ambiguous glob reference: {}", path.join("::")).into());
        }
        Err(Failure::Missing(format!(
            "unresolved reference: {}",
            path.join("::")
        )))
    }

    pub fn import(&self, module: usize, import: &Import) -> Result<Resolution, String> {
        let result = self
            .import_target(module, import, &mut BTreeSet::new())
            .map_err(Failure::detail)?;
        if import.glob && matches!(result.endpoint(), Resolution::External(_)) {
            return Err("external glob exports are unobserved".into());
        }
        Ok(result)
    }

    fn import_target(
        &self,
        module: usize,
        import: &Import,
        visited: &mut BTreeSet<(usize, Vec<String>)>,
    ) -> Result<Resolution, Failure> {
        self.resolve(module, &import.path, &[], visited, Some((module, import)))
    }
}
