# ComfyUI on Runpod — profiles and commands

**Start ComfyUI on a Runpod GPU, keep models on a network volume and keep costs under control.** The native profile CLI `rp` creates the volume and pod, waits for ComfyUI, synchronizes models and workflows, and removes the pod when asked. It needs neither Cockpit nor local Bash, Python or `runpodctl`.

[Quick start](#quick-start) · [Profiles](#profiles) · [Commands](#commands) · [Costs and security](#costs-and-security) · [Troubleshooting](#troubleshooting)

## At a glance

| Profile | GPU | Typical tasks | Network volume |
|---|---|---|---|
| `4090` | RTX 4090, 24 GB | Images (FLUX.2 Klein, Z-Image Turbo, MiniMax H3 T2I) and short H3 videos with audio | `comfyui-volume`, 100 GB |
| your own profile | freely configurable | Your models and workflows | your volume |

The example profile contains neutral placeholder values and no credentials. Prices and timings mentioned here are snapshots from development, not live offers. Always check the [Runpod Console](https://console.runpod.io/) for current prices and availability.

## Requirements

- **On your machine:** the native `rp` binary, an OpenSSH client (`ssh -V`) and an SSH public key registered with Runpod. No local Bash, Python, Cockpit or `runpodctl` is required. The CLI uses the system `ssh` client; existing `~/.runpod/ssh/runpodctl-ssh-key` or `RunPod-Key-Go` keys are picked up automatically as identities, otherwise your normal SSH configuration or agent is used.
- **On the pod:** a Linux container with Bash. Provisioning runs as a Bash script on the pod; your machine connects only via SSH.
- **Account:** your Runpod API key lives in the operating system keychain. Live commands always select the account explicitly with `--account <id>`.
- **Installing the CLI:** Rust 1.88 or newer and Git with HTTPS access (e.g. via `gh auth login`) to the private [`reglev/runpod-rs`](https://github.com/reglev/runpod-rs), which contains `rp`. The finished CLI statically embeds all libraries.
- **Gated models:** accepted license and a read-only token, for example a [Hugging Face token](https://huggingface.co/settings/tokens) for FLUX.2 Klein 9B. Native provisioning sends no auth headers; pre-populate gated files on the network volume before starting. See [`.env.example`](../.env.example); tokens are never committed.

## Quick start

The commands below assume `rp` is installed in your `PATH`. Replace `ACCOUNT_ID` and `POD_ID` with real values before live actions. Change into the example workspace once (`cd comfyui/example`) and omit `--root`; use `--root /path/to/workspace` only when pointing at another workspace.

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
cd comfyui/example
rp profiles list
rp status --profile 4090
rp doctor
```

`profiles list` works without network access. The **profile ID** is shown in its first column: it is the folder name under `conf/` (here `4090`). A workspace can hold multiple profiles, so commands such as `status`, `start` and `stop` require `--profile <ID>`. `doctor` checks the project directory and profile configuration (duplicate IDs, missing engine, etc.) without changing anything; check OpenSSH separately with `ssh -V`. With `--json` every command prints one machine-readable result.

### 4. Validate locally, start, stop

```bash
cd comfyui/example

# Validate locally — no Runpod contact, account or changes:
rp start --profile 4090 --dry-run

# Costly start: keychain account and explicit confirmation:
rp start --profile 4090 --account ACCOUNT_ID --confirm

# Get the exact pod ID for status and stop (or read it in the Runpod Console):
rp pods list --account ACCOUNT_ID

# Status: offline without further flags, live with account and pod ID:
rp status --profile 4090
rp status --profile 4090 --account ACCOUNT_ID --pod-id POD_ID

# Remove the pod: exact ID and name required, volume and models remain:
rp stop --profile 4090 --account ACCOUNT_ID --confirm \
  --pod-id POD_ID --pod-name comfyui-prebuilt
```

The first start with an empty volume downloads the models listed in the profile manifest onto the network volume, so it can take longer. Later pods using the same models and workflows start much faster.

### Open the first workflow

After starting, open **Connect → HTTP Service :8188** in Runpod. Choose a workflow from the sidebar and verify the model names in the workflow. The synchronized workflows appear in the ComfyUI UI under **Workflows → User**.

For license-gated models, clarify access first and manually copy gated weights onto your network volume before starting. Cockpit never copies local credentials into a workspace.

## Profiles

The complete example profile lives at `comfyui/example/conf/4090/`. In a workspace, every profile lives under `conf/<name>/config.env`; the directory name `<name>` is the profile ID used with `--profile` and shown in the first column of `profiles list`. It bundles volume, data center, GPU type, cloud type, ports, cost guard and related files:

| File / folder | Content |
|---|---|
| `config.env` | resources and behavior of the profile |
| `models.txt` | model manifest for synchronization to the volume |
| `workflows/` | ComfyUI workflows synchronized into the workflow sidebar |

### `4090` — images and short video clips

- RTX 4090 with 24 GB, `EU-RO-1`, default `CLOUD_TYPE=SECURE`, pod `comfyui-prebuilt`, volume `comfyui-volume` (100 GB).
- **MiniMax H3:** image generation via the FL2VA model ([`h3-t2i-fl2va.json`](../comfyui/example/conf/4090/workflows/h3-t2i-fl2va.json)) and video with native stereo audio ([`h3-t2v-audio.json`](../comfyui/example/conf/4090/workflows/h3-t2v-audio.json), [`h3-i2v-audio.json`](../comfyui/example/conf/4090/workflows/h3-i2v-audio.json)). Video runs on 24 GB but is slow at 20 steps; the Turbo LoRA with 8 steps is the speed lever.
- **FLUX.2 Klein 9B:** distilled fp8 model for text-to-image and image editing ([`flux2-klein-9b-distilled-txt2img.json`](../comfyui/example/conf/4090/workflows/flux2-klein-9b-distilled-txt2img.json), [`flux2-klein-9b-distilled-image-edit.json`](../comfyui/example/conf/4090/workflows/flux2-klein-9b-distilled-image-edit.json)). The model repository is gated; accept the license on Hugging Face first.
- **Z-Image Turbo:** Apache-2.0 model, 8 sampling steps, about 2–3 seconds per image on the RTX 4090 ([`z-image-turbo-txt2img.json`](../comfyui/example/conf/4090/workflows/z-image-turbo-txt2img.json)).
- **LoRA "Ultra Real":** Civitai download with API key, already wired in the FLUX.2 Klein workflow. Civitai requires a logged-in API key even for public models.

`CLOUD_TYPE=COMMUNITY` is significantly cheaper for the RTX 4090 than `SECURE`, but capacity fluctuates more. The setting only affects creating a new pod: `stop` first, then `start`, when switching from an existing pod.

### Volumes, data centers and new profiles

- A network volume is bound to **one data center** and can be used by **only one pod at a time**. Never run two profiles that use the same volume in parallel.
- Changing regions requires a new volume (`VOLUME_NAME`) and another model sync; the old volume keeps your data.
- To start a workspace from the example, create the workspace directory, run `cp -r comfyui/example/conf ~/Projects/runpod/comfyui/`, then `cd ~/Projects/runpod/comfyui` and run the CLI without `--root`. A new profile is a folder `conf/<name>/` with its own `config.env`, `models.txt` and optional `workflows/`. `profiles list` discovers it automatically.

## Commands

| Command | Effect |
|---|---|
| `rp profiles list [--json]` | List profiles offline |
| `rp doctor [--json]` | Validate project directory and profile configuration without changes |
| `rp status --profile <id>` | Show profile metadata offline |
| `rp status --profile <id> --account <account> --pod-id <pod-id>` | Check pod status and container uptime live; pod name must match the profile |
| `rp start --profile <id> --dry-run` | Validate request locally without Runpod contact, account or changes |
| `rp start --profile <id> --account <account> --confirm [--retry-loops <n> --retry-wait <seconds>]` | Ensure volume/pod, start ComfyUI, sync models and workflows |
| `rp stop --profile <id> --account <account> --confirm --pod-id <pod-id> --pod-name <pod-name>` | Remove the exactly confirmed pod; volume and models remain |

- `--dry-run` validates the request strictly locally (profile, configuration and required flags such as `--pod-id`/`--pod-name` for `stop`). It contacts no Runpod API, needs no account and changes nothing; it is not a live cost estimate.
- `--account` is required for write actions and reads the key only from the system keychain. Accounts are never guessed from project files or environment variables. `--dry-run` needs no account.
- `--retry-loops <n>` (up to 1000) repeats `start` after an explicit GPU capacity rejection, waiting `--retry-wait <seconds>` (5–3600, default 15) in between — the same loop as the Cockpit retry. On Runpod the GPU is very often unavailable in the chosen region for a short time, and a few attempts in a row usually succeed. Any other failure ends the command immediately; `Ctrl+C` cancels the wait.
- `--confirm` explicitly confirms a write action. `stop` additionally requires the exact pod ID and exact pod name from status/Console and re-checks ID, name, volume and state.
- The live query `status --account … --pod-id …` checks pod status and `container_running`; it does not prove that ComfyUI already answers in the container. `start` waits for service readiness.
- `--root <path>` selects a different project directory than the current one; `--help` shows all options.
- `repair-tunnel` and `switch-engine` are LLM profile features; ComfyUI needs no SSH tunnel and no engine switch, and `rp` rejects those commands in a ComfyUI workspace (`UNSUPPORTED_ACTION`).
- ComfyUI is reachable through the Runpod proxy URL; an SSH tunnel is not required.

## Costs and security

- **Hourly prices (snapshot):** RTX 4090 `SECURE` about **$0.74/h**, `COMMUNITY` about **$0.34/h**. Prices and availability can change at any time.
- **Storage costs independently of the pod:** network volumes cost about **$0.07/GB/month** (100 GB ≈ $7/month). The volume persists after `stop` and continues to be billed.
- **`COST_GUARD_HOURS`:** when creating or resuming a stopped pod, the native profile CLI sets a provider-side `stopAt` (example `4090`: 6 h); an already running pod keeps its existing deadline. Runpod stops the pod at the scheduled time. This is **not automatic deletion**: neither pod nor volume is deleted, and the CLI deletes nothing on its own. Without `COST_GUARD_HOURS`, no automatic stop is scheduled.
- **`stop` is explicit:** the command re-checks ID, name, volume and status and removes only the pod. The volume with models, workflows and results remains. Delete volumes only deliberately in the Runpod Console.
- **Check before starting:** use `--dry-run` to verify the local configuration and that the right profile is targeted, and stop the pod after work with `stop`. Do not rely solely on a timer. `Ctrl+C` cancels only the local run; cloud resources already created may keep running and incurring costs.
- **Secrets:** API keys live in the system keychain; `HF_TOKEN` and `CIVITAI_TOKEN` belong only in a git-ignored `.env` or the environment. Documentation and commits contain placeholders only. Prefer read-only Hugging Face tokens.
- **Licenses:** FLUX.2 Klein is gated and not commercially usable without a suitable license; MiniMax H3 uses the MiniMax Community License; Z-Image Turbo is Apache 2.0; Civitai models may have their own terms. Check the model card and license before production use.

## Troubleshooting

| Symptom | Action |
|---|---|
| `ssh` missing or SSH precheck fails | Install an OpenSSH client, check `ssh -V` and register the public key with your Runpod account (`doctor` checks only project and profiles) |
| `stop` is rejected | Provide the exact `--pod-id` and `--pod-name` from `rp pods list --account <account>` or the Runpod Console; the name must match the profile |
| GPU unavailable | Retry automatically with `start --retry-loops 60` (usually a short, temporary shortage), try another profile or `CLOUD_TYPE=COMMUNITY`; the volume is bound to `EU-RO-1`. `stockStatus: Low` is unreliable |
| First start takes long | Models are downloaded to the volume; watch progress and logs in the terminal and check model size and volume capacity |
| Volume full | Check usage, remove unneeded models from the profile manifest or grow the volume in the Console; changing regions requires a new volume |
| FLUX.2: 401/403 or gated | Accept the license on Hugging Face and pre-populate the network volume; native provisioning sends no auth headers |
| H3 workflow reports missing nodes | ComfyUI must be recent enough (H3 requires at least 0.30); check the model manifest notes |
| No access to pod or volume | Check whether another pod holds the same volume; stop it first, then restart |

## Further links

- [Model and cloud configuration `4090`](../comfyui/example/conf/4090/config.env) · [Model list `4090`](../comfyui/example/conf/4090/models.txt) · [Workflows](../comfyui/example/conf/4090/workflows/)
- [Runpod Console](https://console.runpod.io/) · [Runpod documentation](https://docs.runpod.io/) · [Runpod API keys](https://console.runpod.io/user/credentials)
- [Hugging Face tokens](https://huggingface.co/settings/tokens) · [FLUX.2 Klein 9B fp8](https://huggingface.co/black-forest-labs/FLUX.2-klein-9b-fp8) · [Civitai API keys](https://civitai.com/user/account)
- [ComfyUI API keys](https://platform.comfy.org/profile/api-keys) · [MiniMax H3 in ComfyUI](https://docs.comfy.org/tutorials/video/minimax/minimax-h3)
- [LLM guide](LLM.md) · Desktop UI: [`reglev/runpod-cockpit`](https://github.com/reglev/runpod-cockpit) · CLI `rp` and shared Rust libraries: [`reglev/runpod-rs`](https://github.com/reglev/runpod-rs)
