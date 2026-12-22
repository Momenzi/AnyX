# AnyX Upstream Snapshot Reference

- **Upstream Repository:** `Momenzi/Vodka_AMD` (local read-only checkout at `G:\runtimes-vodka\vodka-main`)
- **Upstream Release Tag:** `v0.9.0-amd.1`
- **Upstream Git Commit:** `ac5c01635670803c46723cb414ee62793e41ee71`
- **Snapshot Copy Date:** `2026-12-22`
- **Target Hardware Baseline:** AMD Radeon RX 6600 XT (8 GB GDDR6, RDNA 2 / Navi 23, PCI `0x1002:0x73ff`, Windows D3D12 `amdxc64.dll` `32.0.21045.35002`, SM 6.6, Resource Binding Tier 3, Tiled Resources Tier 4)
- **Isolation Guarantee:** Zero mutable `path =` dependencies to `G:\runtimes-vodka\vodka-main`; `G:\runtimes-vodka\vodka-main`, `G:\VODKA-AMD`, and `C:\Rockstar Games\GTA6` are treated as strictly read-only.

## Copied Snapshot Closure (`vendor/vodka-snapshot/`)

Total copied snapshot: **109 files (~17.14 MB)** — all clean as of `ac5c01635670803c46723cb414ee62793e41ee71` (none of the 4 copied crates had uncommitted edits in `vodka-main`):

1. `vendor/vodka-snapshot/larp-tracy/` — zero-cost Tracy instrumentation stubs (required by `larp-shader` and `larp-pipeline`).
2. `vendor/vodka-snapshot/larp-core/` — shared logging/switch/path utilities (required by `larp-pipeline`).
3. `vendor/vodka-snapshot/larp-pipeline/` — content-addressed cache helpers (`Cache`, `CacheKey`).
4. `vendor/vodka-snapshot/larp-shader/` — Xbox VSH5 / GFX10 -> SM 6.6 DXIL translator, DXBC/DXIL container parser & signer, per-hash shader rules, and embedded translation tables.
5. `vendor/vodka-snapshot/retired_shaders.rs` — read-only copy of `RETIRED` shader list for exact `SHADER_PACK_SHA256` verification parity with `vodka-launcher.exe`.

## Preserved `v0.9.0-amd.1` RDNA 2 Translation Flags & Fixes

All active `v0.9.0-amd.1` RDNA 2 translation semantics inside `vendor/vodka-snapshot/larp-shader` are preserved unmodified:

- **Adapter & Wave Policy:** Native Windows AMD RDNA 2 (`host_amd = true`, `host_rdna2 = true`, `host_nvidia = false`, `host_rx_9000 = false`, `max_wave = 64` with automatic Wave32 fallback on Wave64-unsupported compute programs and `#2573` Wave32 lane masking).
- **CFG & Quad Safety:** `RDNA #164` `join_edges = true`, `no_live_quads` (`without_live_quads`), `classifier_uint = true`, `kill_exclusions = []` on RDNA 2, `promoted_cbv_shift = false`, `null_slot = 606782`.
- **Precision & Fast-FP:** `LARP_AMD_FAST_FP` (`Safe AMD Fast-FP` without unsafe `nnan`/`ninf` assumptions) and `LARP_F16_NATIVE` exact half-precision narrowing (`f16native.rs`).
- **RDNA 2 Visual & Shader Rules:** Global AMD plain-branch rewrite (`#3969` / beach & terrain fix), `coherent_views` + `written_too()` OOB store fix, Darner water mosaic `first_thread_init()`, `#2585` / `WATER_TAPS`, `ROUNDED_POINT_SAMPLES` (`by_hash/rounded_point_samples.rs`), `SUN_TILE_PACK`, `WIDE_TILES`, `cube_arrays` distant streetlamp lighting, DXR `COMMITTED_TRIANGLE_HIT` guards, and `LARP_NO_RT` switch.
- **Replacement Shader Pack Parity:** Exact `SHADER_PACK_SHA256` (`03e8773e743584e3a0e762ad6f9ba4a841188eb80fc4dfc84c0a62004b7a8744`) over the 183 active `shader-replace/` files (excluding `RETIRED`).

## Local Patches Applied Inside `G:\AnyX`

- `vendor/vodka-snapshot/larp-shader/translation_format.rs`: Adjusted workspace root relative paths (`../../Cargo.toml`, `../../Cargo.lock`, `../../rust-toolchain.toml` -> `../../../Cargo.toml`, `../../../Cargo.lock`, `../../../rust-toolchain.toml`) to match `vendor/vodka-snapshot/larp-shader` nesting depth inside `G:\AnyX`. All shader translation logic and rules are 100% unmodified from `v0.9.0-amd.1` (`ac5c01635670803c46723cb414ee62793e41ee71`).
- `rust-toolchain.toml`: Copied upstream toolchain pin (`1.98.1`, `x86_64-pc-windows-msvc`) into `G:\AnyX\rust-toolchain.toml`.
- `crates/anyx-common/`: New standalone library implementing RDNA 2 policy publication, `VICPSHD1`/`VICPSOS1` read-only cache parsers, `SHADER_PACK_SHA256` + per-shader replacement hashing, two-layer keying (Layer A `aot_dxil` vs Layer B `aot_pso`), DXGI / `amdxc64.dll` hardware version probing, and integrity-checked pack storage with silent miss fallback.
- `crates/anyx-aot/`: New standalone CLI (`scan`, `build`, `verify`) with bounded worker threads, `--mode drawn` (default for 8 GB GPUs) / `--mode full`, and `--dry-run` / `--limit` support.
- `runtime-hook/`: Self-contained `ANYX_AOT_DIR` opt-in runtime hook module and Phase 2 integration blueprint for building `G:\AnyX\test_runtime\anyx-vodka.exe`.
