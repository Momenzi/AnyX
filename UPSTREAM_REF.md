# AnyX Upstream Snapshot Reference

- **Upstream Repository:** `Momenzi/Vodka_AMD` (local read-only checkout at `G:\runtimes-vodka\vodka-main`)
- **Upstream Release Tag:** `v0.9.0-amd.1`
- **Upstream Git Commit:** `ac5c01635670803c46723cb414ee62793e41ee71`
- **Snapshot Copy Date:** `2026-12-22`
- **Target Hardware Baseline:** AMD Radeon RX 6600 XT (8 GB GDDR6, RDNA 2 / Navi 23, PCI `0x1002:0x73ff`, Windows D3D12 `amdxc64.dll` `32.0.21045.35002`, SM 6.6, Resource Binding Tier 3, Tiled Resources Tier 4)
- **Isolation Guarantee:** Zero mutable `path =` dependencies to `G:\runtimes-vodka\vodka-main`; `G:\runtimes-vodka\vodka-main`, `G:\VODKA-AMD`, and `C:\Rockstar Games\GTA6` are treated as strictly read-only.

## Copied Snapshot Closure (`vendor/vodka-snapshot/`)

Clean `v0.9.0-amd.1` (`ac5c01635670803c46723cb414ee62793e41ee71`) snapshot extracted via read-only `git archive ac5c016` (zero paths pointing outside `G:\AnyX`):

1. **Phase 1 Translator & Common Closure:** `larp-tracy/`, `larp-core/`, `larp-pipeline/`, `larp-shader/`, `retired_shaders.rs`.
2. **Phase 2 Option C Isolated Runtime Closure:** `larp-pe/`, `larp-loader/`, `larp-formats/`, `larp-deflate/`, `larp-opus/`, `larp-overlay/`, `larp-ultrawide/`, `larp-game/`, `larp-gpu/`, `larp-hle/`, `larp/` (`apps/larp`), and `third-party/{libdeflate-1.27,opus-1.5.2}`.

## Preserved `v0.9.0-amd.1` RDNA 2 Translation Flags & Fixes

All active `v0.9.0-amd.1` RDNA 2 translation semantics and runtime VRAM/residency policies are preserved intact:

- **Adapter & Wave Policy:** Native Windows AMD RDNA 2 (`host_amd = true`, `host_rdna2 = true`, `host_nvidia = false`, `host_rx_9000 = false`, `max_wave = 64` with automatic Wave32 fallback on Wave64-unsupported compute programs and `#2573` Wave32 lane masking).
- **CFG & Quad Safety:** `RDNA #164` `join_edges = true`, `no_live_quads`, `classifier_uint = true`, `kill_exclusions = []` on RDNA 2, `promoted_cbv_shift = false`, `null_slot = 606782`.
- **Precision & Visual Rules:** `LARP_AMD_FAST_FP`, `LARP_F16_NATIVE`, `#3969` plain-branch rewrite, `coherent_views` + `written_too()`, `WATER_TAPS`, `ROUNDED_POINT_SAMPLES`, `SUN_TILE_PACK`, `WIDE_TILES`, `cube_arrays`, `LARP_NO_RT`.
- **RDNA 2 + 8 GB VRAM Stack:** `frame_pacing = off`, `full_tlas_builds = false`, `rt_max_concurrent_builds = 0`, `order_rt_position_copies = false`, `rt_global_barriers`, `bvh_fences`, `stage_post_build_in_vram`, `compact_prebuilt_rt`, tiled `AliasPool`, `LARP_RESIDENCY_HOT_HEAPS`, `LARP_RESIDENCY_RECOVERY`, `PreloadNoDepthMode::Drawn`, `Kind::CardTransient`, `Kind::CardTilesSmall`, `4 MiB CardGeometryTiles`, `16x AF`, DirectStorage zlib-off, `LARP_TEX_BLOCK_MB` & `LARP_RT_SMALL_HEAP_KIB`.
- **Replacement Shader Pack Parity:** Exact `SHADER_PACK_SHA256` (`03e8773e743584e3a0e762ad6f9ba4a841188eb80fc4dfc84c0a62004b7a8744`) over the 183 active `shader-replace/` files.

## Local Patches Applied Inside `G:\AnyX`

- `vendor/vodka-snapshot/larp-shader/translation_format.rs`: Adjusted workspace root relative paths (`../../` → `../../../`) for `vendor/vodka-snapshot/` nesting depth.
- `vendor/vodka-snapshot/larp-deflate/build.rs` & `larp-opus/build.rs`: Adjusted `third-party/` relative path (`../../third-party` → `../third-party`) strictly inside `G:\AnyX`.
- `vendor/vodka-snapshot/larp/build.rs`: Skipped DXC `replacements()` rebuild (isolated runtime reuses read-only `G:\VODKA-AMD\shader-replace` via `LARP_SHADER_REPLACE`) and defaulted `VODKA_BUILD_ID` to `"anyx-v0.9.0-amd.1"`.
- `vendor/vodka-snapshot/larp-gpu/Cargo.toml`: Added workspace dependency `anyx-common`.
- `vendor/vodka-snapshot/larp-gpu/src/pipeline/manifest.rs`: Registered `"ANYX_AOT_DIR"` and `"ANYX_MIP_CAP_8GB"` in `RUNTIME_ONLY` + added unit test.
- `vendor/vodka-snapshot/larp-gpu/src/anyx_aot.rs`, `shader_cache.rs` & `pipeline/blobs.rs`: Wired opt-in `ANYX_AOT_DIR` read-only Layer A DXIL loader (with full `HostShader` binding reconstruction) and Layer B packed AMD PSO blob store (`blobs.anyxpso`) using read-only `Rdna2Policy::snapshot_live` (preserving exact `606_782` `view_title_limit` and `d2162ef5...` translation identity), Layer B priority lookup ahead of NTFS disk opens, per-key rejection tracking + 16-consecutive-rejection circuit breaker, silent fallback, and summary logging.
- `vendor/vodka-snapshot/larp-gpu/src/anyx_mip_cap.rs` & `mips.rs`: Added opt-in zero-disk `ANYX_MIP_CAP_8GB=1` selective mip-0 cap (`>= 2048px`, `>= 8` mips, 2D single-slice BC1/BC3/BC7 only; strictly protecting UI/HUD/fonts/LUTs/cubemaps/arrays/targets/BC5 normal maps/BC4/R8/RG8/R16/RGBA8) + unit tests.
- `vendor/vodka-snapshot/larp-gpu/src/rt.rs`: Added `built_frame` rapid-rebuild detection (`< 30` frames) so static world BLASes reusing recycled title addresses compact quickly (`2` frames under pressure/high slabs, `8` normal) instead of hitting the `120`-frame dynamic-BLAS delay, proactive `largest_first` dedicated `own`-slab compaction when `SLABS_BYTES >= 256 MiB` on `< 10 GiB` GPUs (`32/64/32 MiB/frame`), `COMPACT_SERIALIZE`, and `CompactChurnGuard` backoff + unit tests.
- `crates/anyx-common/` & `crates/anyx-aot/`: Added `host_shader_codec.rs` so `anyx-aot` embeds full `HostShader` bindings into `.dxilpack` artifacts.
- `rust-toolchain.toml`: Copied upstream toolchain pin (`1.98.1`, `x86_64-pc-windows-msvc`).
