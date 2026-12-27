# Runpod Plugins — native LLM and ComfyUI profiles for Runpod

This repository bundles both Runpod profile plugins under one roof: the native
Rust controllers, one generic example per plugin, shared documentation and shared
maintenance tooling. Personal profiles belong in your own workspace or private
repository, never here.

[Try it without a GPU](#try-it-without-a-gpu) · [Standalone setup with vLLM](#standalone-setup-with-vllm) · [Plugin source and workspace](#plugin-source-and-workspace) · [Live start and stop](#live-start-and-stop) · [LLM guide](docs/LLM.md) · [ComfyUI guide](docs/COMFYUI.md)

## Plugins

| Folder | Plugin ID | CLI binary | Generic example | Purpose |
|---|---|---|---|---|
| `llm/` | `runpod.llm` | `runpod-llm` | `example-vllm` — vLLM serving `Qwen/Qwen2.5-7B-Instruct` on RTX 4090, 60 GB volume | Local OpenAI-compatible LLMs with Ollama, llama.cpp, Strata or vLLM profiles |
| `comfyui/` | `runpod.comfyui` | `runpod-comfyui` | `4090` — RTX 4090 24 GB, FLUX.2 Klein, Z-Image Turbo, MiniMax H3, 100 GB volume | ComfyUI images and short videos with audio |

Each plugin folder contains its own `runpod-plugin.toml`, profiles under `conf/`,
and the Rust crate for its CLI. The examples contain neutral values and no
credentials. Before every live start, verify GPU, location, volume name and
models, and compare prices in the [Runpod Console](https://console.runpod.io/).

## Try it without a GPU

**With [Runpod Cockpit](https://github.com/reglev/runpod-cockpit):** open
**Profiles → Add plugin**. Select the plugin folder containing
`runpod-plugin.toml` (`runpod-plugins/llm` or `runpod-plugins/comfyui`), then
choose a workspace for your own profiles. Setup does not start a pod.

**In a terminal:** install [Rust](https://rustup.rs/) 1.88 or newer and Git.
Building requires SSH access to the private
[runpod-rs](https://github.com/reglev/runpod-rs) repository. On Windows the
binaries are `target\release\runpod-llm.exe` and
`target\release\runpod-comfyui.exe`.

```sh
git clone git@github.com:reglev/runpod-plugins.git
cd runpod-plugins
cargo build --release --locked
./target/release/runpod-llm --root llm profiles list
./target/release/runpod-llm --root llm start --profile example-vllm --dry-run
./target/release/runpod-comfyui --root comfyui start --profile 4090 --dry-run
```

The dry runs validate the configuration locally without an API key or cloud
costs. The CLIs are fully usable on their own; Runpod Cockpit is optional.

## Standalone setup with vLLM

The repository is both the source checkout and the example profile pack. To keep
your own profiles separate from Git updates, put them in a workspace directory
and point the CLI at it with `--root`.

1. Create a workspace and a vLLM profile directory. The minimal standalone
   layout is:

   ```text
   ~/Projects/runpod/llm/
   └── conf/
       └── my-vllm/
           ├── config.env
           └── vllm-models.txt
   ```

   Copy the vLLM example into it:

   ```sh
   mkdir -p ~/Projects/runpod/llm/conf/my-vllm
   cp llm/conf/example-vllm/config.env ~/Projects/runpod/llm/conf/my-vllm/
   cp llm/conf/example-vllm/vllm-models.txt ~/Projects/runpod/llm/conf/my-vllm/
   ```

2. Edit `~/Projects/runpod/llm/conf/my-vllm/config.env`:
   - `VOLUME_NAME`, `VOLUME_SIZE_GB` and `DATA_CENTER_ID` select the network
     volume and region.
   - `POD_NAME` is the pod name you confirm later for `status`/`stop`.
   - `GPU_ID` must exist in that region.
   - `VLLM_MODEL_DIR`, `VLLM_SERVED_MODEL` and `VLLM_MODELS_MANIFEST` describe
     the model on the pod. `vllm-models.txt` lists `<file> <url>` pairs
     downloaded flat into `VLLM_MODEL_DIR`.
   - `VLLM_OPENCODE_BASEURL="http://127.0.0.1:8180"` makes `start` set up a
     local SSH tunnel.

3. Validate the workspace from the checkout:

   ```sh
   ./target/release/runpod-llm --root ~/Projects/runpod/llm profiles list
   ./target/release/runpod-llm --root ~/Projects/runpod/llm doctor
   ./target/release/runpod-llm --root ~/Projects/runpod/llm start --profile my-vllm --dry-run
   ```

   The standalone profile needs no local scripts, Bash, Python or Cockpit.
   `runpod-plugin.toml` is only required if the same folder should also be
   registered as a workspace in Runpod Cockpit. If you add it, keep the same
   plugin ID as the source (`id = "runpod.llm"`).

4. Optionally install the binaries into your `PATH` so you do not need the
   clone at runtime:

   ```sh
   cargo install --path llm --locked
   cargo install --path comfyui --locked
   ```

   `cargo install --path <plugin> --locked` builds that plugin from its folder
   and installs the program into Cargo's `~/.cargo/bin` (add `--root ~/.local`
   to install into `~/.local/bin` instead); whichever folder you use must be in
   your `PATH`.

## Plugin source and workspace

Runpod Cockpit separates two folders:

| Role | Example | Purpose |
|---|---|---|
| **Plugin source** | `~/.runpod-cockpit/plugins/llm` (copy or clone of `runpod-plugins/llm`) | Ships `runpod-plugin.toml`, the generic example and optional templates. Safe to update or replace from Git. |
| **Workspace** | `~/Projects/runpod/llm` | Holds your personal, editable profiles and is used as the CLI root (`--root`). Not overwritten by plugin updates. |

When Cockpit sets up an **empty** workspace, it atomically copies only native
data from the source: `runpod-plugin.toml`, root `config.env`, profile
`config.env` files, model manifests (`*models.txt` and referenced manifests),
workflows (`workflows/**/*.json`) and public root
`opencode-provider*.json.j2` templates. Scripts, legacy files, `.env`,
`.active-conf`, tunnel state, batches and secrets are never copied. A non-empty
workspace is reused unchanged if its `runpod-plugin.toml` has the same plugin ID
and it contains at least one valid profile. Setup never starts a pod.

You do not need Cockpit to use either CLI: create the workspace files as shown
above and pass `--root <workspace>`. Cockpit only adds discovery, workspace
registration and a desktop UI around the same native controller.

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
./target/release/runpod-llm --root ~/Projects/runpod/llm start --profile my-vllm --dry-run

# Costly start: keychain account plus explicit confirmation:
./target/release/runpod-llm --root ~/Projects/runpod/llm start --profile my-vllm --account ACCOUNT_ID --confirm

# Get the exact pod ID:
rp pods list --account ACCOUNT_ID

# Check status (offline without account/pod ID, live with both):
./target/release/runpod-llm --root ~/Projects/runpod/llm status --profile my-vllm
./target/release/runpod-llm --root ~/Projects/runpod/llm status --profile my-vllm --account ACCOUNT_ID --pod-id POD_ID

# Remove the pod: exact ID and name are required; the network volume stays:
./target/release/runpod-llm --root ~/Projects/runpod/llm stop --profile my-vllm --account ACCOUNT_ID --confirm \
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
