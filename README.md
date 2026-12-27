# Runpod Plugins — native LLM and ComfyUI profiles for Runpod

This repository bundles two Runpod profile plugins under one roof: the native
Rust controllers, one generic example per plugin, shared documentation and shared
maintenance tooling. Personal profiles belong in your own workspace or private
repository, never here.

Both plugins are fully usable standalone through their native command-line
binaries. [Runpod Cockpit](https://github.com/reglev/runpod-cockpit) is a
separate desktop GUI project that can discover and manage the same plugin
folders and workspaces; using Cockpit is optional.

[Installation](#installation) · [Dry-run examples](#dry-run-examples) · [vLLM setup](#vllm-setup-llm-plugin) · [ComfyUI setup](#comfyui-setup-comfyui-plugin) · [Cockpit workspaces](#using-runpod-cockpit) · [Live start and stop](#live-start-and-stop) · [LLM guide](docs/LLM.md) · [ComfyUI guide](docs/COMFYUI.md)

## Plugins

| Folder | Plugin ID | CLI binary | Generic example | Purpose |
|---|---|---|---|---|
| `llm/` | `runpod.llm` | `runpod-llm` | `qwen38-vllm` — vLLM serving `nvidia/Qwen3.8-Flash-Next-NVFP4` on RTX PRO 6000 Blackwell 96 GB, 160 GB volume | Local OpenAI-compatible LLMs with Ollama, llama.cpp, Strata or vLLM profiles |
| `comfyui/` | `runpod.comfyui` | `runpod-comfyui` | `4090` — RTX 4090 24 GB, FLUX.2 Klein, Z-Image Turbo, MiniMax H3, 100 GB volume | ComfyUI images and short videos with audio |

Each plugin folder contains its own `runpod-plugin.toml`, the Rust crate for its
CLI, and a complete, immediately usable example profile workspace under
`example/conf/` (`llm/example/conf/qwen38-vllm/`,
`comfyui/example/conf/4090/`). The examples contain neutral values and no
credentials. Before every live start, verify GPU, location, volume name and
models, and compare prices in the [Runpod Console](https://console.runpod.io/).

### Why two plugins and two binaries?

`runpod.llm` and `runpod.comfyui` are separate plugin families, not separate
codebases. Both binaries are thin wrappers around the same native controller and
shared Rust libraries in this workspace. The split exists because:

- **Stable plugin identities:** Runpod Cockpit registers one family per plugin
  (`runpod.llm` or `runpod.comfyui`) and stores these IDs in workspaces and
  plugin registrations. Keeping them separate preserves compatibility with
  existing private workspaces.
- **Different capabilities:** LLM profiles additionally support
  `repair-tunnel` and `switch-engine`; ComfyUI profiles only need `start` and
  `stop`.
- **Different profile formats:** LLM profiles detect engines from
  `OLLAMA_PORT`/`LLAMACPP_PORT`/`STRATA_PORT`/`VLLM_PORT` and use engine model
  manifests and OpenCode provider templates. ComfyUI profiles use
  `COMFYUI_PORT`, model manifests and synchronized `workflows/` JSON files.
- **Clear example folders:** each plugin source folder carries its own manifest,
  example profile and kind-specific assets, so Cockpit can select
  `runpod-plugins/llm` or `runpod-plugins/comfyui` independently.

Keeping the two plugin IDs does not require duplicating code: shared logic lives
in `runpod-rs`, and the workspace shares dependencies, CI, hooks and helper
scripts.

## Installation

Requirements: [Rust](https://rustup.rs/) 1.88 or newer, Git with SSH access to
the private [`reglev/runpod-rs`](https://github.com/reglev/runpod-rs) repository
(for the build), and an OpenSSH client (`ssh -V`). On Windows the installed
binaries are `runpod-llm.exe` and `runpod-comfyui.exe`.

Clone the repository once, then install both binaries into your `PATH` with one
shell command:

```sh
git clone git@github.com:reglev/runpod-plugins.git
cd runpod-plugins
cargo install --locked --path llm && cargo install --locked --path comfyui
```

Afterwards you can call `runpod-llm` and `runpod-comfyui` directly from any
directory without keeping the clone around. Each
`cargo install --locked --path <plugin>` call installs into Cargo's
`~/.cargo/bin` (add `--root ~/.local` to each install to put the binaries into
`~/.local/bin` instead); whichever folder you use must be in your `PATH`.

## Dry-run examples

Inside the repository checkout, both examples can be validated locally without a
Runpod account, API key or cloud costs:

```sh
runpod-llm --root llm/example profiles list
runpod-llm --root llm/example doctor
runpod-llm --root llm/example start --profile qwen38-vllm --dry-run
runpod-comfyui --root comfyui/example profiles list
runpod-comfyui --root comfyui/example doctor
runpod-comfyui --root comfyui/example start --profile 4090 --dry-run
```

The dry run checks profile syntax and required settings only; it does not contact
Runpod and is not a live cost estimate.

## vLLM setup (LLM plugin)

The repository ships `llm/example/conf/qwen38-vllm/` as a complete, valid
example profile — that is exactly what the dry-run command above uses directly
with `--root llm/example --profile qwen38-vllm`. It contains:

- `config.env` — vLLM on an RTX PRO 6000 Blackwell (96 GB) in `EU-RO-1`,
  `SECURE` cloud, network volume `llm-vllm` (160 GB), pod `qwen-vllm`,
  template `runpod-torch-v280`, 60 GB container disk, ports 8080/8888/22,
  context length 131072 (128K), FP8 KV cache, `marlin` MoE backend, PLE CPU
  offload (`VLLM_ENGRAM_JSON='{"cpu_offload":true}'`), loopback base URL
  `http://127.0.0.1:8180` for the local SSH tunnel and a 6-hour provider-side
  stop guard.
- `vllm-models.txt` — manifest for `nvidia/Qwen3.8-Flash-Next-NVFP4`
  (132.7 GB across 10 shards plus the 53.7 GB FP8 PLE shard); all listed files
  are downloaded flat into `VLLM_MODEL_DIR` on the network volume.

Copy the complete example into your own workspace so you can edit it freely:

```sh
mkdir -p ~/Projects/runpod/llm
cp -r llm/example/conf ~/Projects/runpod/llm/
```

The workspace now contains `conf/qwen38-vllm/` and is immediately valid:

```sh
runpod-llm --root ~/Projects/runpod/llm profiles list
runpod-llm --root ~/Projects/runpod/llm doctor
runpod-llm --root ~/Projects/runpod/llm start --profile qwen38-vllm --dry-run
```

Optionally rename `~/Projects/runpod/llm/conf/qwen38-vllm/` to your own profile
name and adjust `config.env` before a live start:

- `VOLUME_NAME`, `VOLUME_SIZE_GB` and `DATA_CENTER_ID` select the network volume
  and region.
- `POD_NAME` is the pod name you confirm later for `status`/`stop`.
- `GPU_ID` must exist in that region.
- `VLLM_MODEL_DIR`, `VLLM_SERVED_MODEL` and `VLLM_MODELS_MANIFEST` describe the
  model on the pod. `vllm-models.txt` lists `<file> <url>` pairs downloaded flat
  into `VLLM_MODEL_DIR`.
- `VLLM_OPENCODE_BASEURL="http://127.0.0.1:8180"` makes `start` set up a local
  SSH tunnel.
- The PLE/Engram table (51.2 GB FP8) is kept in pinned host RAM via
  `VLLM_ENGRAM_JSON='{"cpu_offload":true}'`. Before starting, ensure the pod
  cgroup memory limit is at least about 64 GB; otherwise switch to
  `disk_offload` and keep the PLE shard on local container disk.
- The first start downloads the 132.7 GB checkpoint onto the network volume
  while the GPU pod is running. `stop` the pod explicitly after use.

The standalone profile needs no local scripts, Bash, Python or Cockpit. A
`runpod-plugin.toml` in the workspace is only required if the same folder should
also be registered in Runpod Cockpit; if you add it, keep the source plugin ID
(`id = "runpod.llm"`). Other engines work the same way: create
`conf/<name>/config.env` with `OLLAMA_PORT` + `OLLAMA_PULL_MODELS` (Ollama),
`LLAMACPP_PORT` + `llamacpp-models.txt` (llama.cpp) or `STRATA_PORT` (Strata).
See the [LLM guide](docs/LLM.md) for all keys and commands.

## ComfyUI setup (ComfyUI plugin)

The repository ships `comfyui/example/conf/4090/` as a complete, valid example
profile — that is exactly what the dry-run command above uses directly with
`--root comfyui/example --profile 4090`. It contains everything needed for a
working profile:

- `config.env` — RTX 4090 (24 GB) in `EU-RO-1`, `SECURE` cloud, network volume
  `comfyui-volume` (100 GB), pod `comfyui-prebuilt`, ComfyUI CUDA 12.8 template
  `cw3nka7d08`, HTTP port 8188 and a 6-hour provider-side stop guard.
- `models.txt` — model manifest for the network volume: MiniMax H3 (image,
  video and native stereo audio), FLUX.2 Klein 9B fp8 (text-to-image and image
  edit; gated license), FLUX.3 Klein, Z-Image Turbo and the "Ultra Real" LoRA.
  The manifest is applied idempotently, so existing files are not downloaded
  again.
- `workflows/` — seven ready-made ComfyUI workflows synchronized into the
  ComfyUI sidebar: `flux2-klein-9b-distilled-txt2img.json`,
  `flux2-klein-9b-distilled-image-edit.json`,
  `flux3-klein-distilled-t2i.json`, `h3-t2i-fl2va.json`,
  `h3-t2v-audio.json`, `h3-i2v-audio.json` and
  `z-image-turbo-txt2img.json`.

You can use that example directly from the checkout (`runpod-comfyui --root
comfyui/example ... --profile 4090`), or copy it into your own workspace so you
can edit it freely:

```sh
mkdir -p ~/Projects/runpod/comfyui
cp -r comfyui/example/conf ~/Projects/runpod/comfyui/
```

The workspace now contains `conf/4090/` with `config.env`, `models.txt` and
`workflows/`, and is immediately valid:

```sh
runpod-comfyui --root ~/Projects/runpod/comfyui profiles list
runpod-comfyui --root ~/Projects/runpod/comfyui doctor
runpod-comfyui --root ~/Projects/runpod/comfyui start --profile 4090 --dry-run
```

Optionally rename `~/Projects/runpod/comfyui/conf/4090/` to your own profile name
and adjust its `config.env`:

- `VOLUME_NAME`, `VOLUME_SIZE_GB`, `DATA_CENTER_ID`, `GPU_ID`, `TEMPLATE_ID` and
  `CLOUD_TYPE` select the pod and its network volume. A volume is bound to one
  data center and can be mounted by only one pod at a time.
- `POD_NAME` is the pod name you confirm later for `status`/`stop`.
- `MODELS_MANIFEST="models.txt"` points to the model manifest in the same
  profile folder. Download entries are synchronized onto the network volume.
- `COMFYUI_WORKFLOWS_DIR` receives the JSON workflows from `workflows/` so they
  appear in the ComfyUI sidebar under **Workflows → User**.

The example uses neutral resource names, but live starts download large models
and cost money — review GPU, volume, location and licenses before starting.
Details for each model and workflow are in the [ComfyUI guide](docs/COMFYUI.md).

As with the LLM plugin, `runpod-plugin.toml` is optional for CLI-only use and
required only for Cockpit registration; keep the same plugin ID
(`id = "runpod.comfyui"`). See the [ComfyUI guide](docs/COMFYUI.md) for profile
details, workflows, costs and troubleshooting.

## Using Runpod Cockpit

Runpod Cockpit separates two folders:

| Role | Example | Purpose |
|---|---|---|
| **Plugin source** | `~/.runpod-cockpit/plugins/llm` (copy or clone of `runpod-plugins/llm`) | Ships `runpod-plugin.toml`, the complete example under `example/conf/` and optional templates. Safe to update or replace from Git. |
| **Workspace** | `~/Projects/runpod/llm` | Holds your personal, editable profiles in `conf/` and is used as the CLI root (`--root`). Not overwritten by plugin updates. |

The same applies to `runpod-plugins/comfyui` and `~/Projects/runpod/comfyui`. In
Cockpit, open **Profiles → Add plugin**, select the plugin subfolder containing
`runpod-plugin.toml`, then choose the workspace. Setup does not start a pod.

When Cockpit sets up an **empty** workspace, it atomically copies only native
data from the source: `runpod-plugin.toml`, the example profiles from
`example/conf/` (placed into the workspace `conf/`), root `config.env`, model
manifests (`*models.txt` and referenced manifests), workflows
(`workflows/**/*.json`) and public root `opencode-provider*.json.j2` templates.
Scripts, legacy files, `.env`, `.active-conf`, tunnel state, batches and secrets
are never copied. A non-empty workspace is reused unchanged if its
`runpod-plugin.toml` has the same plugin ID and it contains at least one valid
profile.

## Live start and stop

1. Save a Runpod account in the system keychain using Runpod Cockpit or the
   companion CLI [`rp`](https://github.com/reglev/runpod-rs#rp). `rp accounts list`
   prints the account ID. Install OpenSSH and register your public SSH key with
   Runpod. No local Bash is required.
2. Review GPU, volume size and location in your profile and replace `ACCOUNT_ID`
   below with the real ID. **Starting a pod costs money**, including time spent
   downloading models.
3. Run the dry run first, then start and stop explicitly (the same commands work
   for `runpod-comfyui` and its profiles):

```sh
# Local validation only — no Runpod contact, account or changes:
runpod-llm --root ~/Projects/runpod/llm start --profile qwen38-vllm --dry-run

# Costly start: keychain account plus explicit confirmation:
runpod-llm --root ~/Projects/runpod/llm start --profile qwen38-vllm --account ACCOUNT_ID --confirm

# Get the exact pod ID:
rp pods list --account ACCOUNT_ID

# Check status (offline without account/pod ID, live with both):
runpod-llm --root ~/Projects/runpod/llm status --profile qwen38-vllm
runpod-llm --root ~/Projects/runpod/llm status --profile qwen38-vllm --account ACCOUNT_ID --pod-id POD_ID

# Remove the pod: exact ID and name are required; the network volume stays:
runpod-llm --root ~/Projects/runpod/llm stop --profile qwen38-vllm --account ACCOUNT_ID --confirm \
  --pod-id POD_ID --pod-name POD_NAME
```

`COST_GUARD_HOURS` schedules a provider-side stop when a pod is created or a
stopped pod is resumed; it is **not** a deletion. Pods and volumes are never
deleted automatically. `stop` removes only the confirmed pod; the network volume
and its models remain and continue to be billed. Delete volumes only deliberately
in the Runpod Console. `Ctrl+C` cancels only the local run; cloud resources may
keep running.

Secrets stay out of Git: API keys live in the system keychain, while `HF_TOKEN`
and `CIVITAI_TOKEN` belong in a git-ignored `.env` or the environment (see
[`.env.example`](.env.example)). Native provisioning sends no auth headers, so
pre-populate gated model files on the network volume before starting. Check
model licenses before production use.

## Further documentation

- [LLM profiles and commands](docs/LLM.md) — Ollama, llama.cpp, Strata, vLLM,
  tunnels, engine switching and troubleshooting.
- [ComfyUI profiles and commands](docs/COMFYUI.md) — models, workflows, first
  start, costs and troubleshooting.
- [Runpod Console](https://console.runpod.io/) · [Runpod documentation](https://docs.runpod.io/) · [Runpod API keys](https://console.runpod.io/user/credentials)
- Desktop UI: [`reglev/runpod-cockpit`](https://github.com/reglev/runpod-cockpit) · Shared Rust libraries: [`reglev/runpod-rs`](https://github.com/reglev/runpod-rs)
