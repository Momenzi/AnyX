//! Opt-in `RUNTIME_ONLY` AOT hook for `AnyX`'s isolated test runtime
//! (`G:\AnyX\test_runtime\anyx-vodka.exe`).
//!
//! Reads `ANYX_AOT_DIR` from the process environment (never registered as a
//! shader translation switch, so toggling `ANYX_AOT_DIR` never invalidates or
//! recompiles VODKA's own cache). Any miss, driver mismatch, or corrupt entry
//! falls back silently to normal `larp-shader` / D3D12 compilation.

use std::path::PathBuf;
use std::sync::OnceLock;

use anyx_common::keys::{AotMode, LayerAInput, LayerAKey};
use anyx_common::policy::{HostAdapterInfo, Rdna2Policy, probe_host_adapter};
use anyx_common::store::{AotStore, LayerBManifest, LoadedDxil};

/// `RUNTIME_ONLY` environment variable name (register in `manifest.rs::RUNTIME_ONLY`).
pub const ENV_ANYX_AOT_DIR: &str = "ANYX_AOT_DIR";

/// Read-only runtime reader opened once when `ANYX_AOT_DIR` is set.
pub struct AnyxAotRuntime {
    store: AotStore,
    policy: Rdna2Policy,
    policy_fingerprint: String,
    layer_b_drawn: Option<LayerBManifest>,
    layer_b_full: Option<LayerBManifest>,
}

static INSTANCE: OnceLock<Option<AnyxAotRuntime>> = OnceLock::new();

impl AnyxAotRuntime {
    /// Initializes the global AOT reader once if `ANYX_AOT_DIR` points to an
    /// existing AnyX output directory. Returns `None` silently when unset or invalid.
    pub fn global() -> Option<&'static Self> {
        INSTANCE
            .get_or_init(|| {
                let raw = std::env::var_os(ENV_ANYX_AOT_DIR)?;
                let dir = PathBuf::from(raw);
                if !dir.is_dir() {
                    return None;
                }
                let adapter =
                    probe_host_adapter().unwrap_or_else(HostAdapterInfo::rx_6600_xt_default);
                let policy = Rdna2Policy::for_device(adapter.vendor_id, adapter.device_id);
                let policy_fingerprint = policy.policy_fingerprint();
                let store = AotStore::new(dir);

                let layer_b_drawn = store.try_load_layer_b_manifest(
                    adapter.vendor_id,
                    adapter.device_id,
                    &adapter.driver_version,
                    AotMode::Drawn,
                );
                let layer_b_full = store.try_load_layer_b_manifest(
                    adapter.vendor_id,
                    adapter.device_id,
                    &adapter.driver_version,
                    AotMode::Full,
                );

                Some(Self {
                    store,
                    policy,
                    policy_fingerprint,
                    layer_b_drawn,
                    layer_b_full,
                })
            })
            .as_ref()
    }

    /// Looks up a pre-compiled Layer A DXIL artifact. Returns `None` silently
    /// on any miss, checksum failure, or signature mismatch so the caller
    /// transparently falls back to live `larp_shader::emit::translate`.
    pub fn try_load_dxil(
        &self,
        shader_hash: &str,
        stage: &str,
        quad_masked: bool,
        replace_shader_sha256: Option<&str>,
    ) -> Option<LoadedDxil> {
        let key = LayerAKey::derive(&LayerAInput {
            shader_hash: shader_hash.to_owned(),
            stage: stage.to_owned(),
            quad_masked,
            translator_sources_digest: self.policy.translator_sources_digest.clone(),
            policy_fingerprint: self.policy_fingerprint.clone(),
            replace_shader_sha256: replace_shader_sha256.map(str::to_owned),
        });
        self.store.try_load_dxil(&key)
    }

    /// Returns whether a driver-matched Layer B pack (`drawn` or `full`) is available.
    pub fn active_pso_manifest(&self, mode: AotMode) -> Option<&LayerBManifest> {
        match mode {
            AotMode::Drawn => self.layer_b_drawn.as_ref(),
            AotMode::Full => self.layer_b_full.as_ref(),
        }
    }
}
