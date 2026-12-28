# LLM on Runpod — profiles and commands

**Run a local, OpenAI-compatible LLM on a Runpod GPU with reproducible profiles, a persistent model volume and a slim native CLI.** `rp` starts and stops pods, waits for the service, sets up an SSH tunnel when needed and switches engines inside the same pod when profiles allow it. You need neither Cockpit nor local Bash, Python or `runpodctl`.

[Quick start](#quick-start) · [Profiles](#profiles) · [Commands](#commands) · [API and tunnel](#api-and-tunnel) · [Costs and security](#costs-and-security) · [Troubleshooting](#troubleshooting)

## At a glance

| Profile | Engine and model | GPU / volume | Purpose |
|---|---|---|---|
| `qwen38-vllm` | vLLM, `nvidia/Qwen3.8-Flash-Next-NVFP4` | RTX PRO 6000 Blackwell 96 GB · 160 GB | Locally validated example with PLE CPU offload and 128K context |
| your own profile | Ollama, llama.cpp, Strata or vLLM | freely configurable | Your model, GPU and volume |

The example profile contains neutral values and no credentials. Before every live start, verify GPU, location, volume name and model, and compare prices in the [Runpod Console](https://console.runpod.io/).

## Requirements

- **On your machine:** the native `rp` binary, an OpenSSH client (`ssh -V`) and an SSH public key registered with Runpod. No local Bash, Python, Cockpit or `runpodctl` is required. The CLI uses the system `ssh` client; existing `~/.runpod/ssh/runpodctl-ssh-key` or `RunPod-Key-Go` keys are picked up automatically as identities, otherwise your normal SSH configuration or agent is used.
- **On the pod:** a Linux container with Bash and `curl` (for the service check). Provisioning runs as a Bash script on the pod; your machine connects only via OpenSSH.
- **Account:** your Runpod API key lives in the operating system keychain. Live commands always select the account explicitly with `--account <id>`.
- **Installing the CLI:** Rust 1.88 or newer and Git with HTTPS access (e.g. via `gh auth login`) to the private [`reglev/runpod-rs`](https://github.com/reglev/runpod-rs), which contains `rp`. The finished CLI statically embeds all libraries.
- **Gated models:** accepted license and a read-only token, for example a [Hugging Face token](https://huggingface.co/settings/tokens). Native provisioning sends no auth headers; load gated files onto the network volume before starting. See [`.env.example`](../.env.example) for local environment variables; tokens are never committed.

## Quick start

The commands below assume `rp` is installed in your `PATH`. Replace `ACCOUNT_ID` and `POD_ID` with real values before live actions. Change into the example workspace once (`cd llm/example`) and omit `--root`; use `--root /path/to/workspace` only when pointing at another workspace. See [Own profiles and workspaces](#own-profiles-and-workspaces).

### 1. Install the CLI

Prebuilt `rp` binaries come from the [runpod-rs releases](https://github.com/reglev/runpod-rs/releases/latest); the installer puts `rp` into `~/.cargo/bin` (Windows: see the [runpod-rs README](https://github.com/reglev/runpod-rs#install-rp) for the PowerShell variant and manual downloads).

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/reglev/runpod-rs/releases/latest/download/rp-installer.sh | sh
git clone https://github.com/reglev/runpod-plugins.git
cd runpod-plugins
```

### 2. Store the account in the system keychain

Run once with the companion [`rp`](https://github.com/reglev/runpod-rs) CLI. The API key is read from stdin only, never passed as a command-line argument:

```bash
rp accounts add --name work --key-stdin < /path/to/your/key
rp accounts list
```

Use the printed account ID (the `id` column, not the name `work`) for `--account` below. Do not put real keys into shell history.

### 3. Check offline

```bash
cd llm/example
rp profiles list
rp status --profile qwen38-vllm
rp doctor
```

`profiles list` works without network access. The **profile ID** is shown in its first column: it is the folder name under `conf/` (here `qwen38-vllm`), or `@root` for a `config.env` at the workspace root. A workspace can hold multiple profiles, so commands such as `status`, `start` and `stop` require `--profile <ID>`. `doctor` checks the project directory and profile configuration (duplicate IDs, missing engines, etc.) without changing anything; check OpenSSH separately with `ssh -V`. With `--json` every command prints one machine-readable result.

### 4. Validate locally, start, stop

```bash
cd llm/example

# Validate locally — no Runpod contact, account or changes:
rp start --profile qwen38-vllm --dry-run

# Costly start: keychain account and explicit confirmation:
rp start --profile qwen38-vllm --account ACCOUNT_ID --confirm

# Get the exact pod ID for status and stop:
rp pods list --account ACCOUNT_ID

# Status: offline without further flags, live with account and pod ID:
rp status --profile qwen38-vllm
rp status --profile qwen38-vllm --account ACCOUNT_ID --pod-id POD_ID

# Remove the pod: exact ID and name required, volume and models remain:
rp stop --profile qwen38-vllm --account ACCOUNT_ID --confirm \
  --pod-id POD_ID --pod-name qwen-vllm
```

The first start with an empty volume downloads the model files listed in the profile manifest onto the network volume, so it can take longer. Later pods using the same files start much faster.

## Profiles

Every directory profile lives at `conf/<name>/config.env`; the directory name `<name>` is the profile ID used with `--profile` and shown in the first column of `profiles list`. The optional root profile is called `@root` in the CLI and uses `config.env` at the project root. `--profile` selects the profile explicitly, independent of `.active-conf`.

A profile combines resources, engine and model:

| File / key | Content |
|---|---|
| `config.env` | volume, location, GPU, template, ports, engine parameters, cost guard |
| `*models.txt` | model manifest for llama.cpp or vLLM (`<file> <url>` per line) |
| `opencode-provider*.json.j2` | public provider template for OpenCode (no secrets) |

The engine is detected from keys: `OLLAMA_PORT` + `OLLAMA_PULL_MODELS` (Ollama), `LLAMACPP_PORT` (llama.cpp), `STRATA_PORT` (Strata) or `VLLM_PORT` (vLLM). `config.env` is a platform-neutral `KEY="VALUE"` data format, parsed as data and never executed as a shell script. Paths inside refer to the remote pod.

### `qwen38-vllm` — vLLM example

- Serves `nvidia/Qwen3.8-Flash-Next-NVFP4` (132.7 GB total) with the manifest [`llm/example/conf/qwen38-vllm/vllm-models.txt`](../llm/example/conf/qwen38-vllm/vllm-models.txt). The checkpoint uses ModelOpt mixed precision: NVFP4 experts, FP8 attention/MTP/PLE and BF16 for the rest.
- Hardware: RTX PRO 6000 Blackwell Server Edition (96 GB), `EU-RO-1`, `SECURE`, network volume `llm-vllm` (160 GB), 60 GB container disk. The 160 GB volume holds the 132.7 GB checkpoint, pip cache and buffer.
- vLLM is installed into `/opt/vllm-venv` on the container disk; the pip cache is kept on the network volume at `/workspace/vllm/pip-cache`. The manifest lists all 10 model shards plus `model-fp8-mtp-ple.safetensors`, downloaded flat into `VLLM_MODEL_DIR`.
- Runtime: `VLLM_CONTEXT=131072` (128K), `VLLM_MAX_NUM_SEQS=16`, `VLLM_MAX_BATCHED_TOKENS=8192`, FP8 KV cache, `marlin` MoE backend, prefix caching and Qwen3 tool/reasoning parsers.
- The 51.2 GB FP8 PLE table is offloaded to pinned host RAM by `VLLM_ENGRAM_JSON='{"cpu_offload":true}'`. Check the pod cgroup memory limit before starting; if it is below about 64 GB, switch to `disk_offload` and place the PLE shard on local container disk (not on the FUSE volume).
- The profile uses a loopback base URL (`http://127.0.0.1:8180`) so `start` sets up the SSH tunnel. Ports 8080 (API), 8888 and 22 are exposed on the pod.
- The first start downloads the 132.7 GB checkpoint on the GPU pod and can take a long time; it costs GPU time. `stop` the pod explicitly afterwards.
- The complete example profile lives at `llm/example/conf/qwen38-vllm/`. Copy `llm/example/conf/` into your workspace with `cp -r llm/example/conf ~/Projects/runpod/llm/`, or copy the profile folder under a new name and adjust model paths, `VLLM_SERVED_MODEL` and context size.

Other engines work the same way: for Ollama create `conf/<name>/config.env` with `OLLAMA_PORT` and `OLLAMA_PULL_MODELS`, for llama.cpp use `LLAMACPP_PORT` with a `llamacpp-models.txt` manifest, and for Strata use `STRATA_PORT`.

### Own profiles and workspaces

Personal profiles do not belong in this shared repository. Keep them in a separate workspace or private repository and change into it (or pass `--root <path>`) when running the CLI (Cockpit can register and manage the same folders):

```text
my-workspace/
├── runpod-plugin.toml      # optional for standalone use; required for Cockpit registration (same id = "runpod.llm")
├── config.env              # optional @root profile
└── conf/
    └── vllm/       # copied from llm/example/conf/
        ├── config.env
        └── vllm-models.txt
```

The CLI works directly from this folder:

```bash
cd /path/to/my-workspace
rp profiles list
rp status --profile qwen38-vllm
rp doctor
rp start --profile qwen38-vllm --dry-run
```

Runpod Cockpit keeps the **plugin source** (`runpod-plugins/llm` or its clone) separate from the **workspace** (your personal profiles). For an empty workspace, Cockpit copies only native data from the source's `example/conf/` layout: `runpod-plugin.toml`, `config.env`, profile configs, model manifests, `workflows/**/*.json` and public root `opencode-provider*.json.j2` templates. Scripts, archived files, batches, logs, `.env`, `.active-conf`, tunnel state and secrets are not copied. A non-empty compatible workspace with the same plugin ID is reused unchanged. Using `rp` standalone requires neither Cockpit nor the plugin source at runtime once the binary is installed.

On `start`, the volume and pod are found or created based on the profile. An already running, healthy target pod does not trigger an engine restart. `switch-engine` is allowed only between explicitly compatible profiles (`INPLACE_SWITCH=1`, matching `INPLACE_POD_NAMES`, same volume, GPU and template).

## Commands

| Command | Effect |
|---|---|
| `rp profiles list [--json]` | List profiles offline |
| `rp doctor [--json]` | Validate project directory and profile configuration without changes |
| `rp status --profile <id>` | Show profile metadata offline |
| `rp status --profile <id> --account <account> --pod-id <pod-id>` | Check pod status and container uptime live; pod name must match the profile |
| `rp start --profile <id> --dry-run` | Validate request locally without Runpod contact, account or changes |
| `rp start --profile <id> --account <account> --confirm [--retry-loops <n> --retry-wait <seconds>]` | Ensure volume/pod, start service, set up tunnel and run provisioning |
| `rp stop --profile <id> --account <account> --confirm --pod-id <pod-id> --pod-name <pod-name>` | Remove the exactly confirmed pod; volume and models remain |
| `rp switch-engine --profile <target> --dry-run --pod-id <pod-id> --pod-name <old-pod-name>` | Validate in-place switch locally |
| `rp switch-engine --profile <target> --account <account> --confirm --pod-id <pod-id> --pod-name <old-pod-name>` | Switch engine in the running, exactly confirmed pod and rename the pod |
| `rp repair-tunnel --profile <id> --account <account> --confirm [--pod-id <pod-id> --pod-name <pod-name>]` | Rebuild only the SSH tunnel to an existing pod |

- `--dry-run` validates the request strictly locally (profile, configuration and required flags such as `--pod-id`/`--pod-name` for `stop` and `switch-engine`). It contacts no Runpod API, needs no account and changes nothing; it is not a live cost estimate.
- `--account` is required for write actions and reads the key only from the system keychain. Accounts are never guessed from project files or environment variables. `--dry-run` needs no account.
- `--retry-loops <n>` (up to 1000) repeats `start` after an explicit GPU capacity rejection, waiting `--retry-wait <seconds>` (5–3600, default 15) in between — the same loop as the Cockpit retry. On Runpod the GPU is very often unavailable in the chosen region for a short time, and a few attempts in a row usually succeed. Any other failure ends the command immediately; `Ctrl+C` cancels the wait.
- `--confirm` explicitly confirms a write action. `stop` and `switch-engine` additionally require the exact pod ID and exact pod name. For `start` and `repair-tunnel` both are optional; if supplied, they must be given together and match exactly.
- The live query `status --account … --pod-id …` checks pod status and `container_running`; it does not prove that engine or tunnel are ready. `start` waits for service readiness and sets up the tunnel.
- `--root <path>` selects a different project directory than the current one; `--help` shows all options.

### Engine switch and tunnel

An engine switch is allowed only between two profiles that share the same volume, GPU and template and explicitly allow the switch:

```bash
# Target profile and old pod name must match exactly:
rp switch-engine --profile NEW_PROFILE --dry-run \
  --pod-id POD_ID --pod-name OLD_POD_NAME
rp switch-engine --profile NEW_PROFILE --account ACCOUNT_ID --confirm \
  --pod-id POD_ID --pod-name OLD_POD_NAME

# Rebuild only the tunnel while the pod is running and the server is healthy:
rp repair-tunnel --profile qwen38-vllm --account ACCOUNT_ID --confirm
```

A switch stops the previous engine, starts the new one in the same pod and renames the pod to the target name. No new pod or pod ID is created. `--pod-name` is always the old name of the running pod.

## API and tunnel

The services are OpenAI-compatible under `<url>/v1`:

```bash
curl "$BASE_URL"/v1/models
curl "$BASE_URL"/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{"model":"qwen-flash-next-vllm","messages":[{"role":"user","content":"Hello!"}]}'

curl "$BASE_URL"/api/tags   # Ollama: installed models
curl "$BASE_URL"/api/ps     # Ollama: loaded models (GPU/CPU)
```

The public Runpod proxy cuts requests after roughly 60 seconds. For profiles with a loopback base URL (`*_OPENCODE_BASEURL`), `start` therefore sets up a local SSH tunnel, e.g. `http://127.0.0.1:8180`, and checks it. `repair-tunnel` rebuilds only the tunnel to an already running pod without restarting the model or setup. A local port occupied by a foreign process causes an error, never termination of that process.

The template [`llm/opencode-provider.json.j2`](../llm/opencode-provider.json.j2) shows a generic OpenAI-compatible provider block for OpenCode. Custom templates should contain only placeholders and public names.

## Costs and security

- **Check prices:** GPU hourly rates and volume costs depend on type, cloud type and region. Current prices are always in the [Runpod Console](https://console.runpod.io/).
- **Storage costs independently of the pod:** a network volume persists after `stop` and continues to be billed.
- **`COST_GUARD_HOURS`:** when creating or resuming a stopped pod, the native profile CLI sets a provider-side `stopAt`; an already running pod keeps its existing deadline. Runpod stops the pod at the scheduled time. This is **not automatic deletion**: neither pod nor volume is deleted, and the CLI deletes nothing on its own. Without `COST_GUARD_HOURS`, no automatic stop is scheduled.
- **`stop` is explicit:** the command re-checks ID, name, volume and status and removes only the pod. The volume with models, builds and cache remains. Delete volumes only deliberately in the Runpod Console.
- **Check before starting:** use `--dry-run` to verify the local configuration and that the right profile is targeted, and stop the pod after work with `stop`. Do not rely solely on a timer. `Ctrl+C` cancels only the local run; cloud resources already created may keep running. Model downloads on the GPU pod can cost money before the service answers.
- **Secrets:** API keys live in the system keychain; `HF_TOKEN` and `CIVITAI_TOKEN` belong only in a git-ignored `.env` or the environment. Documentation and commits contain placeholders only. Prefer read-only Hugging Face tokens.
- **Licenses:** check the model card and license terms of the model before using outputs in production.

## Troubleshooting

| Symptom | Action |
|---|---|
| `ssh` missing or SSH precheck fails | Install an OpenSSH client, check `ssh -V` and register the public key with your Runpod account (`doctor` checks only project and profiles) |
| `stop` or `switch-engine` is rejected | Provide the exact `--pod-id` and `--pod-name`; for `switch-engine`, `--pod-name` is the old pod name and `--profile` is the target profile |
| GPU unavailable | Volume and profile are bound to a location. Retry automatically with `start --retry-loops 60` (usually a short, temporary shortage), or try another profile/region with a matching volume |
| Start hangs during model download | SSH connection may drop; run `start` again. Watch download progress in the terminal and check volume capacity |
| First request: 499 or SSL EOF | The public proxy cuts after about 60 s; check the loopback tunnel with `status` and run `repair-tunnel` if needed |
| Ollama unreachable | Check `status`; inspect pod logs at `/workspace/setup.log` and `/workspace/ollama-server.log` |
| vLLM fails at startup with host memory pressure | The PLE table needs about 51 GB pinned host RAM; check `/sys/fs/cgroup/memory.max` or switch `VLLM_ENGRAM_JSON` to `disk_offload` with the PLE shard on local disk |
| Model OOM | Lower context size in the profile, ensure only one model is loaded, or choose a GPU with more VRAM |
| Tunnel missing or port occupied | Run `repair-tunnel`; check whether a foreign process holds the local port. The CLI never terminates foreign processes |
| `switch-engine` is rejected | Check volume, GPU, template and `INPLACE_SWITCH`/`INPLACE_POD_NAMES` on both profiles |
| Volume full | Remove unneeded models/builds or grow the volume in the Console; changing regions requires a new volume |
| Gated model: 401/403 | Accept the license and load files onto the network volume before starting; the native provisioning path sends no auth headers |

## Further links

- [OpenCode](https://opencode.ai/) · [Hugging Face tokens](https://huggingface.co/settings/tokens)
- [Runpod Console](https://console.runpod.io/) · [Runpod documentation](https://docs.runpod.io/) · [Runpod API keys](https://console.runpod.io/user/credentials)
- [ComfyUI guide](COMFYUI.md) · Desktop UI: [`reglev/runpod-cockpit`](https://github.com/reglev/runpod-cockpit) · CLI `rp` and shared Rust libraries: [`reglev/runpod-rs`](https://github.com/reglev/runpod-rs)
