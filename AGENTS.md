# AGENTS.md — runpod-plugins

Monorepo for the Runpod LLM and ComfyUI profile plugins. The native Rust
controllers and both profile CLIs live here; provisioning runs as a generated
Bash script on the remote pod. Locally, only OpenSSH and the native binaries are
needed — no local Bash, Python, `runpodctl`, `jq` or `curl` for deployments.

## Hard rules

- **No credentials in the repo — not even in `*.md`.** No real tokens, keys,
  passwords or private keys, neither in files nor in commit messages, issues or
  PR text. Only placeholders are allowed: `HF_TOKEN="..."`,
  `API_KEY=<your-key>`, `TOKEN=$HF_TOKEN`, `apikey: not-needed`.
  `RUNPOD_API_KEY`, `HF_TOKEN`, `CIVITAI_TOKEN` come from the keychain,
  environment or a git-ignored `.env`. CI blocks violations (gitleaks + docs
  scan).
- **No automatic cloud deletion.** `stop` removes only the explicitly confirmed
  pod; volumes are never deleted automatically. `COST_GUARD_HOURS` only sets a
  provider-side stop, not a deletion. Live actions need `--account` and
  `--confirm`; use `--dry-run` first.
- **No personal profiles in this shared repo.** Only the generic examples
  (`llm/example/conf/qwen38-vllm`, `comfyui/example/conf/4090`) live here. Personal profiles,
  volumes, measurements and credentials belong in a private workspace or
  private repository.
- **A network volume is bound exclusively to one pod.** Never run profiles that
  share the same volume at the same time.
- **Costs accrue per pod hour and per volume GB/month.** Prices and
  availability change; always check the Runpod Console.

## Layout

- `Cargo.toml` — Cargo workspace with members `llm` and `comfyui`.
- `llm/` — LLM plugin (`runpod.llm`): `runpod-plugin.toml`, example profile
  `example/conf/qwen38-vllm/`, provider template, Rust crate and CLI tests.
- `comfyui/` — ComfyUI plugin (`runpod.comfyui`): `runpod-plugin.toml`, example
  profile `example/conf/4090/` with model manifest and workflows, Rust crate
  and CLI tests.
- `README.md` — shared overview, standalone setup and plugin/workspace model.
- `docs/LLM.md`, `docs/COMFYUI.md` — detailed CLI guides per plugin.
- `tools/` — local checks mirrored by `.github/workflows/ci.yml`.

Profiles are detected by keys: `OLLAMA_PORT` + `OLLAMA_PULL_MODELS` (Ollama),
`LLAMACPP_PORT` (llama.cpp), `STRATA_PORT` (Strata), `VLLM_PORT` (vLLM) or
ComfyUI keys such as `COMFYUI_PORT`. `config.env` is a platform-neutral
`KEY="VALUE"` data format, parsed as data and never executed as a shell script;
paths inside refer to the pod.

A Cockpit workspace copies only `runpod-plugin.toml`, `config.env`, profile
configs, model manifests, workflows and public `opencode-provider*.json.j2`
templates. Scripts, archived files, `.env`, `.active-conf`, tunnel state,
batches and secrets must not land there. Standalone use works without Cockpit
by pointing `--root` at a workspace with `conf/<profile>/config.env` and its
manifest/workflows.

## Commands

```bash
cargo build --release --locked
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
(cd llm/example && ../../target/release/runpod-llm profiles list)
(cd llm/example && ../../target/release/runpod-llm doctor)
(cd llm/example && ../../target/release/runpod-llm start --profile qwen38-vllm --dry-run)
(cd comfyui/example && ../../target/release/runpod-comfyui profiles list)
(cd comfyui/example && ../../target/release/runpod-comfyui doctor)
(cd comfyui/example && ../../target/release/runpod-comfyui start --profile 4090 --dry-run)
```

## Code conventions

- Rust code, comments and commits in English; docs in English.
- No secrets in logs, error messages, docs or configs. No shell expansion of
  config values; remote scripts are quoted safely.
- Old shell/Python deployments do not belong on `main`; only the native Rust
  controllers, generic examples and maintenance tools remain here.
- Add new models through the profile manifests (`*models.txt` or
  `OLLAMA_PULL_MODELS`).
- Git: branch is `main`. Before committing, check `git status --short -uall` and
  address changes per file.

## CI and verification

`.github/workflows/ci.yml` checks shell helper scripts, docs for credentials and
secret scans. Locally:

```bash
./tools/check.sh
```

Additionally run `cargo fmt --check`, `cargo test --locked` and
`cargo clippy --locked --all-targets -- -D warnings` before every Rust commit.
Live runs against Runpod cost money and require explicit confirmation; remove
the pod with `stop` afterwards and keep an eye on the volume.
