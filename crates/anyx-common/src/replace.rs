//! Read-only `shader-replace/` scanner and `SHADER_PACK_SHA256` verifier
//! matching `Vodka_AMD v0.9.0-amd.1` (`pcsetup.rs` + `retired_shaders.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

include!("../../../vendor/vodka-snapshot/retired_shaders.rs");

/// Pinned `Vodka_AMD v0.9.0-amd.1` release shader-replace pack fingerprint
/// (matches `launcher/src-tauri/src/pcsetup.rs::SHADER_PACK_SHA256`).
pub const V090_SHADER_PACK_SHA256: &str =
    "03e8773e743584e3a0e762ad6f9ba4a841188eb80fc4dfc84c0a62004b7a8744";

/// Whether a filename (`<hash>.<stage>.<ext>`) belongs to a retired replacement.
pub fn is_retired_filename(name: &str) -> bool {
    RETIRED
        .iter()
        .any(|r| name.strip_prefix(r).is_some_and(|rest| rest.starts_with('.')))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceFileEntry {
    pub rel_path: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub retired: bool,
    pub shader_stem: Option<String>,
    pub extension: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderReplaceSummary {
    pub root: String,
    pub pack_sha256: String,
    pub expected_v090_sha256: String,
    pub matches_v090_pack: bool,
    pub total_files: usize,
    pub active_files: usize,
    pub retired_files: usize,
    pub active_dxil_shaders: usize,
    pub total_bytes: u64,
}

/// Read-only inventory of a `shader-replace/` directory.
#[derive(Debug, Clone)]
pub struct ShaderReplacePack {
    pub root: PathBuf,
    /// Exact pack digest computed over sorted POSIX relative paths using
    /// `name_utf8 || 0x00 || raw_sha256_32bytes` (same formula as `pcsetup.rs`).
    pub pack_sha256: String,
    pub files: Vec<ReplaceFileEntry>,
    /// Per-shader (`"<hash16>.<stage>"`) composite SHA-256 over all non-retired
    /// files for that shader (`.dxil`, `.views`, `.interface`, `.cbvs`, `.srvs`,
    /// `.tsrvs`, `.tuavs`). Editing a single shader's replacement changes ONLY
    /// its entry here, preserving Layer A keys for every other shader.
    pub per_shader_sha256: BTreeMap<String, String>,
    /// Map of active `"<hash16>.<stage>"` -> relative path to its `.dxil` file.
    pub active_dxil: BTreeMap<String, PathBuf>,
    pub active_files: usize,
    pub retired_files: usize,
    pub total_bytes: u64,
}

impl ShaderReplacePack {
    /// Scans `dir` read-only and computes both the whole-pack `SHADER_PACK_SHA256`
    /// and per-shader digests.
    pub fn load(dir: &Path) -> Result<Self> {
        let mut rel_paths = Vec::new();
        collect_files(dir, dir, &mut rel_paths)
            .with_context(|| format!("scanning shader-replace directory {}", dir.display()))?;
        rel_paths.sort_unstable();

        let mut files = Vec::with_capacity(rel_paths.len());
        let mut pack_hasher = Sha256::new();
        let mut per_stem_files: BTreeMap<String, Vec<(String, [u8; 32])>> = BTreeMap::new();
        let mut active_dxil = BTreeMap::new();
        let mut active_files = 0usize;
        let mut retired_files = 0usize;
        let mut total_bytes = 0u64;

        for rel_path in rel_paths {
            let full = dir.join(rel_path.replace('/', std::path::MAIN_SEPARATOR_STR));
            let (raw_sha, size_bytes) = sha256_file(&full)
                .with_context(|| format!("hashing replacement file {}", full.display()))?;
            let sha256_hex = hex_lower(&raw_sha);
            total_bytes += size_bytes;

            let file_name = rel_path.rsplit('/').next().unwrap_or(&rel_path);
            let retired = !rel_path.contains('/') && is_retired_filename(file_name);
            if retired {
                retired_files += 1;
            } else {
                active_files += 1;
                // Match `pcsetup.rs::shader_fingerprint_with`:
                // `pack.update(name.as_bytes()); pack.update([0]); pack.update(digest.finalize());`
                pack_hasher.update(rel_path.as_bytes());
                pack_hasher.update([0]);
                pack_hasher.update(raw_sha);
            }

            let (shader_stem, extension) = if !rel_path.contains('/') {
                parse_shader_filename(file_name)
            } else {
                (None, full.extension().and_then(|e| e.to_str()).map(str::to_owned))
            };

            if !retired {
                if let Some(ref stem) = shader_stem {
                    per_stem_files
                        .entry(stem.clone())
                        .or_default()
                        .push((rel_path.clone(), raw_sha));
                    if extension.as_deref() == Some("dxil") {
                        active_dxil.insert(stem.clone(), full);
                    }
                }
            }

            files.push(ReplaceFileEntry {
                rel_path,
                sha256_hex,
                size_bytes,
                retired,
                shader_stem,
                extension,
            });
        }

        let pack_sha256 = hex_lower(&pack_hasher.finalize());
        let mut per_shader_sha256 = BTreeMap::new();
        for (stem, mut parts) in per_stem_files {
            parts.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            let mut h = Sha256::new();
            for (name, digest) in parts {
                h.update(name.as_bytes());
                h.update([0]);
                h.update(digest);
            }
            per_shader_sha256.insert(stem, hex_lower(&h.finalize()));
        }

        Ok(Self {
            root: dir.to_path_buf(),
            pack_sha256,
            files,
            per_shader_sha256,
            active_dxil,
            active_files,
            retired_files,
            total_bytes,
        })
    }

    pub fn matches_v090_pack(&self) -> bool {
        self.pack_sha256.eq_ignore_ascii_case(V090_SHADER_PACK_SHA256)
    }

    /// Returns the per-shader replacement digest for `(shader_hash, stage)` if
    /// an active replacement exists.
    pub fn digest_for(&self, shader_hash: &str, stage: &str) -> Option<&str> {
        let key = format!("{shader_hash}.{stage}");
        self.per_shader_sha256.get(&key).map(String::as_str)
    }

    /// Returns the path to an active replacement `.dxil` for `(shader_hash, stage)`.
    pub fn dxil_path_for(&self, shader_hash: &str, stage: &str) -> Option<&Path> {
        let key = format!("{shader_hash}.{stage}");
        self.active_dxil.get(&key).map(PathBuf::as_path)
    }

    pub fn summary(&self) -> ShaderReplaceSummary {
        ShaderReplaceSummary {
            root: self.root.display().to_string(),
            pack_sha256: self.pack_sha256.clone(),
            expected_v090_sha256: V090_SHADER_PACK_SHA256.to_owned(),
            matches_v090_pack: self.matches_v090_pack(),
            total_files: self.files.len(),
            active_files: self.active_files,
            retired_files: self.retired_files,
            active_dxil_shaders: self.active_dxil.len(),
            total_bytes: self.total_bytes,
        }
    }

    pub fn active_shader_hashes(&self) -> BTreeSet<String> {
        self.active_dxil
            .keys()
            .filter_map(|k| k.split('.').next().map(str::to_owned))
            .collect()
    }
}

fn collect_files(root: &Path, current: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            collect_files(root, &path, out)?;
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> io::Result<([u8; 32], u64)> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    let out: [u8; 32] = hasher.finalize().into();
    Ok((out, total))
}

fn parse_shader_filename(name: &str) -> (Option<String>, Option<String>) {
    let mut parts = name.split('.');
    let Some(hash) = parts.next() else {
        return (None, None);
    };
    let Some(stage) = parts.next() else {
        return (None, None);
    };
    let Some(ext) = parts.next() else {
        return (None, None);
    };
    if parts.next().is_some() {
        return (None, None);
    }
    let valid_hash = hash.len() == 16 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let valid_stage = matches!(stage, "vertex" | "pixel" | "compute" | "mesh");
    if valid_hash && valid_stage {
        (Some(format!("{hash}.{stage}")), Some(ext.to_owned()))
    } else {
        (None, Some(ext.to_owned()))
    }
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}
