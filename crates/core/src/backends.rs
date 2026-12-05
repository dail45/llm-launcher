//! Registry of inference engine builds (llama.cpp, RustingStrata): detection, version, parameter schema and devices.
use crate::gpu::GpuInfo;
use crate::help_parser::{self, BackendDevice, ParamSchema};
use crate::paths;
use crate::proc_util::run_capture;
use crate::types::{new_id, now, Backend, BackendKind, EngineKind};
use anyhow::{bail, Result};
use regex::Regex;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn find_server_bin(dir: &Path) -> Option<PathBuf> {
    let name = paths::exe_name("llama-server");
    if dir.is_file() {
        return Some(dir.to_path_buf());
    }
    for cand in [dir.join(&name), dir.join("bin").join(&name), dir.join("build").join("bin").join(&name), dir.join("build").join("bin").join("Release").join(&name)] {
        if cand.is_file() {
            return Some(cand);
        }
    }
    walkdir::WalkDir::new(dir)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(&name))
        .map(|e| e.into_path())
}

pub fn find_server_bin_for(engine: EngineKind, dir: &Path) -> Option<PathBuf> {
    match engine {
        EngineKind::LlamaCpp => find_server_bin(dir),
        EngineKind::RustingStrata => {
            if dir.is_file() {
                return Some(dir.to_path_buf());
            }
            let primary = paths::exe_name("rustingstrata");
            let alt = if cfg!(windows) {
                "rustingstrata-windows-x86_64.exe"
            } else {
                "rustingstrata-linux-x86_64"
            };
            for cand in [
                dir.join(&primary),
                dir.join("bin").join(&primary),
                dir.join(alt),
                dir.join("bin").join(alt),
            ] {
                if cand.is_file() {
                    return Some(cand);
                }
            }
            walkdir::WalkDir::new(dir)
                .max_depth(4)
                .into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
                .find(|e| {
                    let fname = e.file_name().to_string_lossy().to_lowercase();
                    if !fname.starts_with("rustingstrata") {
                        return false;
                    }
                    if cfg!(windows) {
                        fname.ends_with(".exe")
                    } else {
                        !matches!(
                            Path::new(&fname).extension().and_then(|s| s.to_str()),
                            Some("json" | "md" | "txt" | "zip" | "sha256" | "sig" | "gz" | "tar")
                        )
                    }
                })
                .map(|e| e.into_path())
        }
    }
}

fn bin_fingerprint(p: &Path) -> String {
    let md = std::fs::metadata(p).ok();
    let mut h = Sha256::new();
    h.update(p.to_string_lossy().as_bytes());
    if let Some(m) = md {
        h.update(m.len().to_le_bytes());
        if let Ok(t) = m.modified() {
            if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                h.update(d.as_secs().to_le_bytes());
            }
        }
    }
    hex::encode(&h.finalize()[..12])
}

/// Bump when the --help parser changes so cached schemas are re-parsed.
const SCHEMA_VERSION: u32 = 3;

fn schema_cache_path(hash: &str) -> PathBuf {
    paths::data_dir().join("schemas").join(format!("{hash}-v{SCHEMA_VERSION}.json"))
}

/// The cached schema was produced by an older parser (or is missing).
pub fn schema_outdated(b: &Backend) -> bool {
    b.bin_hash.as_ref().map(|h| !schema_cache_path(h).is_file()).unwrap_or(false)
}

pub fn load_schema(b: &Backend) -> Option<ParamSchema> {
    let h = b.bin_hash.as_ref()?;
    let s = std::fs::read_to_string(schema_cache_path(h)).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn parse_version(text: &str) -> (Option<String>, Option<String>) {
    let re = Regex::new(r"version:\s*(\d+)\s*\(([0-9a-fA-F]+)\)").unwrap();
    if let Some(c) = re.captures(text) {
        return (Some(c[1].to_string()), Some(c[2].to_string()));
    }
    let re2 = Regex::new(r"(?i)version[:\s]+([\w.\-]+)").unwrap();
    (re2.captures(text).map(|c| c[1].to_string()), None)
}

pub fn parse_version_for(engine: EngineKind, text: &str) -> (Option<String>, Option<String>) {
    match engine {
        EngineKind::LlamaCpp => parse_version(text),
        EngineKind::RustingStrata => {
            let re = Regex::new(r"(?i)rustingstrata\s+v?([\w.\-]+)").unwrap();
            if let Some(c) = re.captures(text) {
                return (Some(c[1].to_string()), None);
            }
            parse_version(text)
        }
    }
}

/// Synthesize Strata device indices ("0", "1", ...) from system GPUs (CUDA/NVIDIA first, preserving relative order).
pub fn synthesize_strata_devices(gpus: &[GpuInfo]) -> Vec<BackendDevice> {
    let mut ordered: Vec<&GpuInfo> = gpus.iter().collect();
    ordered.sort_by_key(|g| if g.vendor.eq_ignore_ascii_case("NVIDIA") { 0u8 } else { 1u8 });
    ordered
        .into_iter()
        .enumerate()
        .map(|(i, g)| BackendDevice {
            id: i.to_string(),
            name: g.name.clone(),
            total_mib: Some(g.total_bytes >> 20),
            free_mib: Some(g.free_bytes >> 20),
        })
        .collect()
}

/// Detect / refresh a backend: version, --help schema (cached by binary fingerprint), devices.
pub async fn scan(mut b: Backend, gpus: &[GpuInfo]) -> Result<(Backend, ParamSchema)> {
    let Some(bin) = find_server_bin_for(b.engine, Path::new(&b.dir)) else {
        match b.engine {
            EngineKind::LlamaCpp => bail!("llama-server не найден в {}", b.dir),
            EngineKind::RustingStrata => bail!("rustingstrata не найден в {}", b.dir),
        }
    };
    b.server_bin = bin.to_string_lossy().into();
    let dir = bin.parent().unwrap_or(Path::new(".")).to_path_buf();
    b.bench_bin = match b.engine {
        EngineKind::LlamaCpp => {
            let bench = dir.join(paths::exe_name("llama-bench"));
            bench.is_file().then(|| bench.to_string_lossy().into())
        }
        EngineKind::RustingStrata => None,
    };
    let hash = bin_fingerprint(&bin);

    let v = run_capture(&bin, &["--version"], Duration::from_secs(30)).await.unwrap_or_default();
    let (ver, commit) = parse_version_for(b.engine, &v);
    b.version = ver;
    b.commit = commit;

    let schema = match (b.bin_hash.as_deref() == Some(&hash)).then(|| load_schema(&b)).flatten() {
        Some(s) => s,
        None => {
            let help_args: &[&str] = match b.engine {
                EngineKind::LlamaCpp => &["--help"],
                EngineKind::RustingStrata => &["serve", "--help"],
            };
            let help = run_capture(&bin, help_args, Duration::from_secs(30)).await?;
            let s = help_parser::parse_help_for(b.engine, &help);
            if s.params.len() < 5 {
                bail!("не удалось разобрать --help (найдено {} параметров)", s.params.len());
            }
            let p = schema_cache_path(&hash);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&p, serde_json::to_string(&s)?)?;
            s
        }
    };
    b.bin_hash = Some(hash);
    match b.engine {
        EngineKind::LlamaCpp => {
            let devs = run_capture(&bin, &["--list-devices"], Duration::from_secs(60)).await.unwrap_or_default();
            b.devices = help_parser::parse_devices(&devs);
            if b.kind == BackendKind::Other {
                let k = b.devices.first().map(|d| BackendKind::guess(&d.id)).unwrap_or_default();
                b.kind = if k != BackendKind::Other { k } else { BackendKind::guess(&b.dir) };
            }
        }
        EngineKind::RustingStrata => {
            b.devices = synthesize_strata_devices(gpus);
        }
    }

    b.features = features_of(b.engine, &schema);
    b.scan_error = None;
    Ok((b, schema))
}

/// Features: cache types and notable flags (used for preset compatibility checks).
pub fn features_of(engine: EngineKind, s: &ParamSchema) -> Vec<String> {
    let mut f: Vec<String> = match engine {
        EngineKind::LlamaCpp => s.choices("--cache-type-k").into_iter().map(|c| format!("cache-type:{c}")).collect(),
        EngineKind::RustingStrata => {
            let mut v = vec![
                "engine:rusting_strata".to_string(),
                "vram-resize".to_string(),
                "native-anthropic".to_string(),
                "calibrate".to_string(),
            ];
            for c in s.choices("--kv") {
                v.push(format!("kv:{c}"));
            }
            v
        }
    };
    for p in &s.params {
        f.push(p.id.clone());
    }
    f.sort();
    f.dedup();
    f
}

pub fn missing_features(b: &Backend, required: &[String]) -> Vec<String> {
    required.iter().filter(|r| !b.features.contains(r)).cloned().collect()
}

pub fn new_backend(name: &str, dir: &str) -> Backend {
    new_backend_with_engine(name, dir, EngineKind::LlamaCpp)
}

pub fn new_backend_with_engine(name: &str, dir: &str, engine: EngineKind) -> Backend {
    let kind = match engine {
        EngineKind::LlamaCpp => BackendKind::guess(&format!("{name} {dir}")),
        EngineKind::RustingStrata => BackendKind::Other,
    };
    Backend {
        id: new_id(),
        name: name.to_string(),
        engine,
        kind,
        dir: dir.to_string(),
        created_at: now(),
        ..Default::default()
    }
}
