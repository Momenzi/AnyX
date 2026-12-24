<p align="center">
  <img src="docs/anyx-architecture.jpg" alt="AnyX Architecture - Offline AOT Shader Pre-Compiler & VRAM Optimizer for AMD RDNA 2" width="100%" />
</p>

# AnyX - Offline AOT Shader & AMD PSO Pre-Compiler for RDNA 2

> **Early Experimental Open-Source Project**
>
> **AnyX** is a standalone Rust AOT (Ahead-of-Time) shader pre-compiler, single-file AMD D3D12 PSO blob packer, and 8 GB VRAM optimization toolkit designed for AMD RDNA 2 GPUs (tested on **AMD Radeon RX 6600 XT 8 GB**, Windows D3D12) alongside [Vodka_AMD](https://github.com/Momenzi/Vodka_AMD).
>
> **This repository contains no original game files, game code, game assets, saves, caches, or proprietary SDK binaries.**

## Why AnyX Exists

Classic D3D12 shader translation layers store up to ~900,000 tiny individual cached pipeline files across 256 NTFS subdirectories (`blobs/00..ff/`). On Windows, opening thousands of tiny NTFS files during loading and gameplay causes multi-second stalls and frame-time spikes (`100-790 ms`).

AnyX splits offline caching into **two independent layers**:

1. **Layer A (`aot_dxil`) - Driver-Independent Pre-Translated DXIL:**
   - Pre-translates and signs Xbox shaders into validated DXIL packs (`9,835` drawn shaders in `--mode drawn`, or full cache in `--mode full`).
   - Keyed by shader hash, RDNA 2 `HostPolicy`, and per-shader `shader-replace/` SHA-256 so **AMD Adrenalin driver updates never force re-translating shaders**.
2. **Layer B (`blobs.anyxpso`) - Packed Single-File AMD PSO Store (`ANYXPB01`):**
   - Packs validated AMD D3D12 `GetCachedBlob()` tokens (~954-byte DxCache references) into one contiguous binary file with an in-RAM sorted 28-byte index table and BLAKE3 integrity checksums.
   - Replaces ~900k NTFS per-file opens with lock-free O(log N) binary search + `seek_read` (`~2,800x` faster disk reads; verified **4,996/4,996 hits + 50,412 skipped, 0 misses, 71.8 s saved in 2.4 s**).
   - **Fast O(K) `--pack-blobs drawn` mode:** Reads `<cache>/pipelines/anyx-used-blobs.txt` (recorded by `Vodka_AMD`) and opens ONLY active blobs directly without scanning ~900k NTFS entries - cutting HDD build times from **~4-4.5 hours down to a few minutes** (and **< 2 seconds** on SSD).
   - **Automatic Safety Circuit Breaker:** Validates `vendor_id`, `device_id`, and `amdxc64.dll` UMD version before loading Layer B. On any driver rejection, retries cleanly with `CachedPSO = null` and trips a session fallback after 16 consecutive rejections while keeping Layer A active.

## Benchmark Comparison

<p align="center">
  <img src="docs/anyx-vs-classic-benchmark.jpg" alt="AnyX vs Classic Vodka - Offline AOT Cache & 8 GB VRAM Optimization Benchmark" width="100%" />
</p>

## Quick Start (`anyx-aot` CLI)

```powershell
# Build release CLI
cargo build --release -p anyx-aot

# 1. Read-only inventory scan of an existing VODKA cache
.\target\release\anyx-aot.exe scan `
  --cache-dir G:\VODKA-AMD\cache `
  --replace-dir G:\VODKA-AMD\shader-replace

# 2. Fast O(K) build (Layer A DXIL + active drawn AMD PSO blobs)
.\target\release\anyx-aot.exe build `
  --cache-dir G:\VODKA-AMD\cache `
  --replace-dir G:\VODKA-AMD\shader-replace `
  --out G:\AnyX\out\aot `
  --mode drawn `
  --pack-blobs drawn `
  --threads 8

# 3. Verify integrity (BLAKE3, DXIL signing, GPU/driver header, SHADER_PACK_SHA256)
.\target\release\anyx-aot.exe verify `
  --out G:\AnyX\out\aot `
  --replace-dir G:\VODKA-AMD\shader-replace
```

### Storage Notes
- **SSD is strongly recommended** when packing all ~908k blobs (`--pack-blobs all`). On an **HDD**, `--pack-blobs all` takes **~4 to 4.5 hours** due to NTFS metadata overhead across ~900k tiny files.
- Use **`--pack-blobs drawn`** (after playing one session with `Vodka_AMD` so `anyx-used-blobs.txt` is populated) for fast O(K) packing of only active blobs, or **`--pack-blobs none`** to refresh Layer A DXIL in ~1-2 minutes while keeping an existing `blobs.anyxpso`.

## Repository Layout

- `crates/anyx-common/` - Shared RDNA 2 policy fingerprint, two-layer AOT manifest keying, pure-Rust SHA-256 `shader-replace/` pack verifier, `blobs.anyxpso` streaming builder/reader, and read-only VODKA cache parsers.
- `crates/anyx-aot/` - Multi-threaded offline AOT pre-compiler CLI (`scan`, `build`, `verify`).
- `runtime-hook/` - Opt-in `RUNTIME_ONLY` runtime hooks (`ANYX_AOT_DIR`, `ANYX_MIP_CAP_8GB`) for `larp-gpu`.
- `vendor/vodka-snapshot/` - Isolated read-only snapshot of upstream `Vodka_AMD` crates (see `UPSTREAM_REF.md`).

## Contributing

Pull requests, benchmarks on other AMD RDNA 2 / RDNA 3 / RDNA 4 GPUs, and improvements to `anyx-common` / `anyx-aot` are very welcome!
- Run unit tests before opening a PR: `cargo test -p anyx-common -p anyx-aot`
- Keep `anyx-common` free of extra external crypto dependencies that alter `blake3`'s `Cargo.lock` entries when integrated into `Vodka_AMD`.

## License

Licensed under **GPL-3.0-or-later** (see [LICENSE](LICENSE)).
