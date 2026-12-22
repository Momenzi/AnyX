//! Opt-in `RUNTIME_ONLY` Phase 1 AOT DXIL loader (`ANYX_AOT_DIR`) for
//! `G:\AnyX\test_runtime\anyx-vodka.exe`.
//!
//! Reads a verified AnyX Layer A store (`aot_dxil/manifest-dxil.json` +
//! checksummed `.dxilpack` files) strictly read-only. Any miss, policy
//! mismatch, or corrupt entry falls back silently to normal `larp-shader`
//! translation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use anyx_common::keys::LayerAKey;
use anyx_common::policy::{HostAdapterInfo, Rdna2Policy, probe_host_adapter};
use anyx_common::store::{AotStore, DxilSourceKind};
use larp_shader::emit::{self, HostShader};

pub const ENV_ANYX_AOT_DIR: &str = "ANYX_AOT_DIR";

/// Conservative empirical average Xbox->DXIL translation cost saved per AOT hit
/// on RX 6600 XT host CPUs (used only for telemetry reporting).
const EST_TRANSLATE_US_PER_SHADER: u64 = 12_000;

struct IndexedEntry {
    key: LayerAKey,
    replaced: bool,
}

struct AotState {
    store: AotStore,
    /// Map `(shader_hash_16hex, quad_masked)` -> Layer A key.
    index: HashMap<(String, bool), IndexedEntry>,
    hits: AtomicU64,
    misses: AtomicU64,
    replaced: AtomicU64,
    load_us: AtomicU64,
    logged_bucket: AtomicU64,
}

static STATE: OnceLock<Option<AotState>> = OnceLock::new();

fn state() -> Option<&'static AotState> {
    STATE
        .get_or_init(|| {
            let raw = std::env::var_os(ENV_ANYX_AOT_DIR)?;
            let dir = PathBuf::from(raw);
            if !dir.is_dir() {
                tracing::warn!(dir = %dir.display(), "anyx-aot: ANYX_AOT_DIR does not exist; falling back to normal translation");
                return None;
            }
            let store = AotStore::new(dir.clone());
            let manifest = match store.read_layer_a_manifest() {
                Ok(m) => m,
                Err(e) => {
                    tracing::warn!(dir = %dir.display(), error = %e, "anyx-aot: unreadable Layer A manifest; falling back silently");
                    return None;
                }
            };
            let adapter = probe_host_adapter().unwrap_or_else(HostAdapterInfo::rx_6600_xt_default);
            let live_policy = Rdna2Policy::for_device(adapter.vendor_id, adapter.device_id);
            let live_fp = live_policy.policy_fingerprint();
            if manifest.translator_sources_digest != emit::key::SOURCES_DIGEST
                || manifest.policy_fingerprint != live_fp
            {
                tracing::warn!(
                    manifest_policy = %manifest.policy_fingerprint,
                    live_policy = %live_fp,
                    "anyx-aot: policy or translator digest mismatch; falling back silently to normal translation"
                );
                return None;
            }

            let mut index = HashMap::with_capacity(manifest.entries.len());
            for (key_str, entry) in &manifest.entries {
                index.insert(
                    (entry.shader_hash.clone(), entry.quad_masked),
                    IndexedEntry {
                        key: LayerAKey(key_str.clone()),
                        replaced: entry.source_kind == DxilSourceKind::Replaced,
                    },
                );
            }
            tracing::info!(
                dir = %dir.display(),
                indexed = index.len(),
                policy = %live_fp,
                "anyx-aot: loaded read-only Layer A DXIL manifest (ANYX_AOT_DIR)"
            );
            Some(AotState {
                store,
                index,
                hits: AtomicU64::new(0),
                misses: AtomicU64::new(0),
                replaced: AtomicU64::new(0),
                load_us: AtomicU64::new(0),
                logged_bucket: AtomicU64::new(0),
            })
        })
        .as_ref()
}

/// Attempts to serve a pre-translated `HostShader` from `ANYX_AOT_DIR`.
/// Returns `None` silently on any miss, corrupt pack, or missing binding metadata.
pub(crate) fn try_load(container: &[u8], quad_masked: bool) -> Option<HostShader> {
    let st = state()?;
    let hash = blake3::hash(container).to_hex()[..16].to_owned();
    let Some(indexed) = st.index.get(&(hash, quad_masked)) else {
        st.misses.fetch_add(1, Ordering::Relaxed);
        maybe_log_summary(st);
        return None;
    };

    let t0 = Instant::now();
    let loaded = st.store.try_load_dxil(&indexed.key);
    let host_shader = loaded.and_then(|l| l.into_host_shader());
    match host_shader {
        Some(shader) => {
            let elapsed_us = t0.elapsed().as_micros() as u64;
            st.load_us.fetch_add(elapsed_us, Ordering::Relaxed);
            st.hits.fetch_add(1, Ordering::Relaxed);
            if indexed.replaced {
                st.replaced.fetch_add(1, Ordering::Relaxed);
            }
            maybe_log_summary(st);
            Some(shader)
        }
        None => {
            st.misses.fetch_add(1, Ordering::Relaxed);
            maybe_log_summary(st);
            None
        }
    }
}

fn maybe_log_summary(st: &AotState) {
    let hits = st.hits.load(Ordering::Relaxed);
    let misses = st.misses.load(Ordering::Relaxed);
    let total = hits + misses;
    // Log at 1, 64, 256, and every 500 lookups thereafter.
    let bucket = if total == 1 {
        1
    } else if total == 64 {
        2
    } else if total == 256 {
        3
    } else if total >= 500 && total.is_multiple_of(500) {
        3 + (total / 500)
    } else {
        return;
    };
    let prev = st.logged_bucket.swap(bucket, Ordering::Relaxed);
    if prev >= bucket {
        return;
    }
    let replaced = st.replaced.load(Ordering::Relaxed);
    let load_us = st.load_us.load(Ordering::Relaxed);
    let saved_us = hits.saturating_mul(EST_TRANSLATE_US_PER_SHADER).saturating_sub(load_us);
    tracing::info!(
        hits,
        misses,
        replaced,
        ms_saved = format_args!("{:.1}", saved_us as f64 / 1000.0),
        "anyx-aot: dxil summary"
    );
}
