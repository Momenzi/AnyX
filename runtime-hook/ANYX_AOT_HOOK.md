# AnyX Isolated Runtime Hook (`test_runtime/anyx-vodka.exe`)

This document specifies the exact Phase 2 wiring step to build an isolated test
runtime binary at `G:\AnyX\test_runtime\anyx-vodka.exe` **without ever modifying**
`G:\runtimes-vodka\vodka-main` or `G:\VODKA-AMD`.

## Why Phase 1 Stopped Before Full Runtime Duplication
`Vodka_AMD v0.9.0-amd.1`'s full `vodka.exe` closure requires copying and compiling
`larp-gpu` (+ C++ D3D12MA), `larp-hle`, `larp-cpu`, `larp-sys`, `larp-app`, and
`larp-cli` (~600+ files and a multi-minute LTO link). Per Phase 1 Step 3.4, Phase 1
delivers the verified `anyx-aot` CLI, `anyx-common` two-layer store, and the
drop-in runtime hook module ([anyx_aot_hook.rs](file:///G:/AnyX/runtime-hook/anyx_aot_hook.rs))
so `anyx-aot` builds and passes full verification cleanly first.

## Exact Minimal Steps for Phase 2 (`G:\AnyX\test_runtime\anyx-vodka.exe`)
1. Copy the remaining runtime crates from `G:\runtimes-vodka\vodka-main\crates\`
   into `G:\AnyX\vendor\vodka-snapshot\` (read-only copy; keep `vodka-main` untouched):
   - `larp-gpu`, `larp-hle`, `larp-cpu`, `larp-sys`, `larp-app`, `larp-cli`
2. Add them to `G:\AnyX\Cargo.toml` and add `anyx-common = { workspace = true }`
   to `G:\AnyX\vendor\vodka-snapshot\larp-gpu\Cargo.toml`.
3. Wire [anyx_aot_hook.rs](file:///G:/AnyX/runtime-hook/anyx_aot_hook.rs) inside
   the vendored `larp-gpu` copy ONLY:
   - **`manifest.rs`**: Add `"ANYX_AOT_DIR"` to `RUNTIME_ONLY` so toggling AOT
     never triggers shader cache invalidation or recompilation.
   - **`pipeline/mod.rs` (`Shader::translate` / shader cache lookup)**: Before
     calling `larp_shader::emit::translate`, query
     `AnyxAotRuntime::global().and_then(|r| r.try_load_dxil(&hash, stage, quad, replace_digest))`.
     On hit, use the pre-validated signed DXIL; on miss or error, fall back
     silently to `larp_shader::emit::translate`.
   - **`pipeline/blobs.rs` (`PreloadNoDepthMode::Drawn`)**: Optionally consult
     `active_pso_manifest(AotMode::Drawn)` for driver-matched Layer B blobs.
4. Preserve every `Vodka_AMD v0.9.0-amd.1` RDNA 2 + 8 GB VRAM fix intact inside
   the vendored snapshot:
   - `frame_pacing = off`
   - `full_tlas_builds = false`, `rt_max_concurrent_builds = 0`, `order_rt_position_copies = false`
   - `rt_global_barriers`, `bvh_fences`, `stage_post_build_in_vram`, `compact_prebuilt_rt`
   - Tiled `AliasPool`, `< 10 GiB` auto streaming (`3/8`, max `2,800 MiB`), `(budget / 24).max(224 MiB)` margin
   - `LARP_RESIDENCY_HOT_HEAPS`, `LARP_RESIDENCY_RECOVERY`
   - `Kind::CardTransient`, `Kind::CardTilesSmall`, `4 MiB CardGeometryTiles`
   - `PreloadNoDepthMode::Drawn`, `16x AF`, DirectStorage zlib-off
5. Build and copy the isolated binary strictly inside `G:\AnyX\`:
   ```powershell
   Set-Location G:\AnyX
   cargo build --release -p larp-cli
   Copy-Item G:\AnyX\target\release\vodka.exe G:\AnyX\test_runtime\anyx-vodka.exe -Force
   ```
6. Stage isolated writable folders so `G:\VODKA-AMD\settings.ini` and `G:\VODKA-AMD\cache`
   are NEVER touched during A/B testing:
   - Writable data/settings: `G:\AnyX\test_runtime\data` (copy `settings.ini` here)
   - Writable cache: `G:\AnyX\test_runtime\cache`
   - Read-only `shader-replace/`: `LARP_SHADER_REPLACE=G:\VODKA-AMD\shader-replace`
   - Read-only AOT pack: `ANYX_AOT_DIR=G:\AnyX\out\aot`
