use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub type Error = Box<dyn std::error::Error>;
pub const ROOTS: [&str; 2] = ["fixture-oracle", "init-fixture"];

#[derive(Clone, Deserialize)]
pub struct Target {
    pub name: String,
    pub kind: Vec<String>,
    pub src_path: PathBuf,
}

#[derive(Clone, Deserialize)]
pub struct Dependency {
    pub name: String,
    pub rename: Option<String>,
    pub path: Option<PathBuf>,
    pub kind: Option<String>,
    pub target: Option<String>,
    pub optional: bool,
}

#[derive(Clone, Deserialize)]
pub struct Package {
    pub name: String,
    pub manifest_path: PathBuf,
    pub targets: Vec<Target>,
    pub dependencies: Vec<Dependency>,
    pub features: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    workspace_root: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CargoObservation {
    manifest: String,
    stdout: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Observations {
    schema: String,
    compiler: String,
    cargo: Vec<CargoObservation>,
    snapshots: BTreeMap<String, String>,
}

pub struct Input {
    pub root: PathBuf,
    pub packages: Vec<Package>,
    pub compiler: String,
    pub snapshots: BTreeMap<String, String>,
    pub sources: BTreeSet<String>,
}

pub fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn bounded_bytes(path: &Path, maximum: u64) -> Result<Vec<u8>, Error> {
    let before = fs::symlink_metadata(path)?;
    if !before.is_file() || before.len() > maximum {
        return Err("bounded regular input required".into());
    }
    let mut file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("opened input is not regular".into());
    }
    let mut bytes = Vec::new();
    (&mut file).take(maximum + 1).read_to_end(&mut bytes)?;
    let after = fs::symlink_metadata(path)?;
    if bytes.len() as u64 != before.len()
        || bytes.len() as u64 > maximum
        || !after.is_file()
        || after.len() != before.len()
        || after.modified()? != before.modified()?
    {
        return Err("input changed during bounded read".into());
    }
    Ok(bytes)
}

impl Input {
    pub fn load(root: PathBuf, observations: PathBuf) -> Result<Self, Error> {
        if !observations.is_absolute() {
            return Err("absolute original observations path required".into());
        }
        let observed: Observations =
            serde_json::from_slice(&bounded_bytes(&observations, 12 * 1024 * 1024)?)?;
        if observed.schema != "keeper-rust-tool-observations-v1"
            || observed.cargo.len() != ROOTS.len()
        {
            return Err("unsupported original observation contract".into());
        }
        let root = root.canonicalize()?;
        let compiler = observed.compiler;
        if !compiler.lines().any(|line| line == "release: 1.97.1")
            || !compiler
                .lines()
                .any(|line| line == "host: x86_64-unknown-linux-gnu")
        {
            return Err(
                "this source profile requires the actual Rust 1.97.1 Linux x86-64 compiler".into(),
            );
        }
        let mut input = Self {
            root,
            packages: Vec::new(),
            compiler,
            snapshots: BTreeMap::new(),
            sources: BTreeSet::new(),
        };
        for (position, root) in ROOTS.into_iter().enumerate() {
            let manifest = format!("{root}/Cargo.toml");
            input.read(&manifest)?;
            input.read(&format!("{root}/Cargo.lock"))?;
            let original = &observed.cargo[position];
            if original.manifest != manifest
                || original.stdout.len() > 4 * 1024 * 1024
                || digest(original.stdout.as_bytes()) != original.sha256
            {
                return Err("original Cargo output identity mismatch".into());
            }
            let metadata: Metadata = serde_json::from_str(&original.stdout)?;
            if metadata.workspace_root != input.root.join(root) {
                return Err("Cargo workspace root mismatch".into());
            }
            for package in metadata.packages {
                let path = input.relative(&package.manifest_path)?;
                input.read(&path)?;
                if !input
                    .packages
                    .iter()
                    .any(|old| old.manifest_path == package.manifest_path)
                {
                    input.packages.push(package);
                }
            }
            input.census(
                &input.root.join(root),
                &input.root.join(root).join("target"),
            )?;
        }
        input.read("fixture-oracle/rust-toolchain.toml")?;
        if input.snapshots != observed.snapshots {
            return Err("Cargo input snapshot mismatch".into());
        }
        input
            .packages
            .sort_by(|a, b| a.manifest_path.cmp(&b.manifest_path));
        if input.sources.is_empty() || input.packages.is_empty() {
            return Err("empty native source universe".into());
        }
        Ok(input)
    }

    pub fn relative(&self, candidate: &Path) -> Result<String, Error> {
        let absolute = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            self.root.join(candidate)
        };
        let relative = absolute.strip_prefix(&self.root)?;
        let mut path = self.root.clone();
        for part in relative.components() {
            match part {
                std::path::Component::Normal(value) => {
                    path.push(value);
                    if fs::symlink_metadata(&path)?.file_type().is_symlink() {
                        return Err("symlink source path".into());
                    }
                }
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir if path != self.root => {
                    path.pop();
                }
                _ => return Err("source path escapes repository".into()),
            }
        }
        if path.canonicalize()? != path {
            return Err("noncanonical source identity".into());
        }
        Ok(path
            .strip_prefix(&self.root)?
            .to_str()
            .ok_or("non-UTF-8 source path")?
            .replace('\\', "/"))
    }

    pub fn read(&mut self, path: &str) -> Result<String, Error> {
        let relative = self.relative(Path::new(path))?;
        let absolute = self.root.join(&relative);
        let bytes = bounded_bytes(&absolute, 2 * 1024 * 1024)?;
        let hash = digest(&bytes);
        if let Some(before) = self.snapshots.insert(relative.clone(), hash.clone())
            && before != hash
        {
            return Err(format!("source changed during observation: {relative}").into());
        }
        if self.snapshots.len() > 1024 {
            return Err("source snapshot limit".into());
        }
        Ok(String::from_utf8(bytes)?)
    }

    fn census(&mut self, path: &Path, target: &Path) -> Result<(), Error> {
        if path == target {
            return Ok(());
        }
        let meta = fs::symlink_metadata(path)?;
        if meta.file_type().is_symlink() {
            return Err(format!("source census symlink: {}", path.display()).into());
        }
        if meta.is_dir() {
            for entry in fs::read_dir(path)? {
                self.census(&entry?.path(), target)?;
            }
        } else if meta.is_file() && path.extension().is_some_and(|extension| extension == "rs") {
            self.sources.insert(self.relative(path)?);
            if self.sources.len() > 512 {
                return Err("source census limit".into());
            }
        }
        Ok(())
    }

    pub fn verify(&mut self) -> Result<(), Error> {
        for path in self.snapshots.keys().cloned().collect::<Vec<_>>() {
            self.read(&path)?;
        }
        let before = self.sources.clone();
        self.sources.clear();
        for root in ROOTS {
            self.census(&self.root.join(root), &self.root.join(root).join("target"))?;
        }
        if self.sources != before {
            return Err("source census changed during observation".into());
        }
        Ok(())
    }
}
