use serde_json::Value;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

const COMFY_BIN: &str = env!("CARGO_BIN_EXE_runpod-comfyui");
const SECRET_KEYS: &[&str] = &[
    "runpod_api_key",
    "hf_token",
    "secret_token",
    "opencode_api_key",
    "strata_api_token",
    "vllm_api_key",
    "db_password",
    "webhook_secret",
];

static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let sequence = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "runpod-comfyui-cli-{label}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temporary test directory");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_file(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent directory");
    }
    fs::write(path, contents).expect("write test file");
}

fn run_raw(args: &[OsString]) -> Output {
    Command::new(COMFY_BIN)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("failed to run {COMFY_BIN}: {error}"))
}

fn run_json_command(root: &Path, args: &[&str]) -> Output {
    let mut full = vec![
        OsString::from("--root"),
        root.as_os_str().to_os_string(),
        OsString::from("--json"),
    ];
    full.extend(args.iter().map(OsString::from));
    run_raw(&full)
}

fn run_human_command(root: &Path, args: &[&str]) -> Output {
    let mut full = vec![OsString::from("--root"), root.as_os_str().to_os_string()];
    full.extend(args.iter().map(OsString::from));
    run_raw(&full)
}

fn output_text(output: &Output) -> String {
    format!(
        "status={:?}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn json_output(output: &Output) -> Value {
    assert!(
        output.status.success(),
        "command failed:\n{}",
        output_text(output)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.trim().is_empty(),
        "successful command wrote to stderr:\n{}",
        output_text(output)
    );
    let stdout = String::from_utf8(output.stdout.clone()).expect("stdout must be UTF-8");
    serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("stdout is not valid JSON ({error}):\n{stdout}"))
}

fn profile<'a>(catalog: &'a Value, id: &str) -> &'a Value {
    catalog["profiles"]
        .as_array()
        .expect("profiles must be an array")
        .iter()
        .find(|profile| profile["id"] == id)
        .unwrap_or_else(|| panic!("missing profile {id:?} in {catalog}"))
}

fn profile_ids(catalog: &Value) -> Vec<&str> {
    catalog["profiles"]
        .as_array()
        .expect("profiles must be an array")
        .iter()
        .map(|profile| profile["id"].as_str().expect("profile id must be a string"))
        .collect()
}

fn assert_no_secrets(text: &str, secrets: &[&str]) {
    for secret in secrets {
        assert!(
            !text.contains(secret),
            "output leaked secret value {secret:?}:\n{text}"
        );
    }
    let lower = text.to_ascii_lowercase();
    for key in SECRET_KEYS {
        assert!(
            !lower.contains(key),
            "output leaked secret field {key:?}:\n{text}"
        );
    }
}

fn assert_json_has_no_secret_keys(value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                let lower = key.to_ascii_lowercase();
                for secret_key in SECRET_KEYS {
                    assert!(
                        !lower.contains(secret_key),
                        "JSON output contains secret field {key:?}"
                    );
                }
                assert_json_has_no_secret_keys(value);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_json_has_no_secret_keys(item);
            }
        }
        _ => {}
    }
}

fn assert_json_has_no_carriage_returns(value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                assert!(!key.contains('\r'), "JSON key contains CR: {key:?}");
                assert_json_has_no_carriage_returns(value);
            }
        }
        Value::Array(items) => {
            for item in items {
                assert_json_has_no_carriage_returns(item);
            }
        }
        Value::String(text) => {
            assert!(
                !text.contains('\r'),
                "JSON string value contains CR: {text:?}"
            );
        }
        _ => {}
    }
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

#[test]
fn profiles_list_status_describe_and_doctor_offline() {
    let temp = TempDir::new("comfy root with spaces");
    let root = temp.path();

    write_file(
        &root.join("config.env"),
        concat!(
            "POD_NAME=\"ignored-root\"\n",
            "GPU_ID=\"NVIDIA RTX 4090\"\n",
            "RUNPOD_API_KEY=\"rpa_root_config_secret\"\n",
        ),
    );
    write_file(
        &root.join("conf/4090/config.env"),
        concat!(
            "POD_NAME=\"comfyui-prebuilt\"\n",
            "GPU_ID=\"NVIDIA GeForce RTX 4090\"\n",
            "VOLUME_NAME=\"comfyui-volume\"\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\n",
            "COMFYUI_PORT=8188\n",
            "RUNPOD_API_KEY=\"rpa_comfy_secret_value\"\n",
            "WEBHOOK_SECRET=\"comfy_webhook_secret_value\"\n",
        ),
    );
    write_file(
        &root.join("conf/rtxpro6000/config.env"),
        concat!(
            "POD_NAME=\"comfyui-rtxpro\"\n",
            "GPU_ID=\"NVIDIA RTX PRO 6000 Blackwell\"\n",
            "VOLUME_NAME=\"comfyui-volume\"\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\n",
            "COMFYUI_PORT=8188\n",
        ),
    );
    write_file(&root.join(".active-conf"), "conf/4090/config.env\n");

    let secrets = [
        "rpa_root_config_secret",
        "rpa_comfy_secret_value",
        "comfy_webhook_secret_value",
    ];

    let list_output = run_json_command(root, &["profiles", "list"]);
    let catalog = json_output(&list_output);
    assert_no_secrets(&output_text(&list_output), &secrets);
    assert_json_has_no_secret_keys(&catalog);
    assert_eq!(catalog["protocol"], 1);
    assert_eq!(catalog["plugin"], "runpod.comfyui");
    assert_eq!(catalog["active"], "4090");
    let ids = profile_ids(&catalog);
    assert_eq!(ids, vec!["4090", "rtxpro6000"]);
    assert!(!ids.contains(&"@root"));

    let active = profile(&catalog, "4090");
    assert_eq!(active["engine"], "ComfyUI");
    assert_eq!(active["pod_name"], "comfyui-prebuilt");
    assert_eq!(active["volume_name"], "comfyui-volume");
    assert_eq!(active["gpu"], "NVIDIA GeForce RTX 4090");
    assert_eq!(active["location"], "EU-RO-1");

    let rtxpro = profile(&catalog, "rtxpro6000");
    assert_eq!(rtxpro["engine"], "ComfyUI");
    assert_eq!(rtxpro["pod_name"], "comfyui-rtxpro");
    assert_eq!(rtxpro["gpu"], "NVIDIA RTX PRO 6000 Blackwell");

    let status_output = run_json_command(root, &["status", "--profile", "4090"]);
    let status = json_output(&status_output);
    assert_no_secrets(&output_text(&status_output), &secrets);
    assert_json_has_no_secret_keys(&status);
    assert_eq!(status["protocol"], 1);
    assert_eq!(status["plugin"], "runpod.comfyui");
    assert_eq!(status["profile"], "4090");
    assert_eq!(status["mode"], "offline");
    assert_eq!(status["status"], "configured");
    assert_eq!(status["engine"], "ComfyUI");
    assert_eq!(status["pod_name"], "comfyui-prebuilt");
    assert_eq!(status["volume_name"], "comfyui-volume");
    assert_eq!(status["gpu"], "NVIDIA GeForce RTX 4090");
    assert_eq!(status["location"], "EU-RO-1");

    let describe_output = run_json_command(root, &["describe"]);
    let describe = json_output(&describe_output);
    assert_no_secrets(&output_text(&describe_output), &secrets);
    assert_eq!(describe["protocol"], 1);
    assert_eq!(describe["plugin"], "runpod.comfyui");
    assert_eq!(describe["name"], "ComfyUI Profile");
    let capabilities = describe["capabilities"]
        .as_array()
        .expect("capabilities must be an array");
    for expected in ["profiles.list", "status", "doctor", "start", "stop"] {
        assert!(
            capabilities.iter().any(|capability| capability == expected),
            "missing capability {expected}"
        );
    }
    assert_eq!(
        capabilities,
        &vec![
            Value::from("profiles.list"),
            Value::from("status"),
            Value::from("doctor"),
            Value::from("start"),
            Value::from("stop"),
        ]
    );
    let human_describe = run_human_command(root, &["describe"]);
    assert!(human_describe.status.success());
    let human_describe_text = output_text(&human_describe);
    assert!(
        human_describe_text.contains("Capabilities: profiles.list, status, doctor, start, stop")
    );
    assert!(!human_describe_text.contains("repair-tunnel"));
    assert!(!human_describe_text.contains("switch-engine"));
    let manifest = include_str!("../runpod-plugin.toml");
    for capability in capabilities {
        let capability = capability.as_str().expect("capability string");
        assert!(
            manifest.contains(&format!("\"{capability}\"")),
            "manifest missing capability {capability}"
        );
    }

    let doctor_output = run_json_command(root, &["doctor"]);
    let doctor = json_output(&doctor_output);
    assert_no_secrets(&output_text(&doctor_output), &secrets);
    assert_json_has_no_secret_keys(&doctor);
    assert_eq!(doctor["protocol"], 1);
    assert_eq!(doctor["plugin"], "runpod.comfyui");
    assert_eq!(doctor["ok"], true);
    assert_eq!(doctor["profiles"], 2);
    assert_eq!(doctor["active"], "4090");
    assert_eq!(doctor["issues"].as_array().map(Vec::len), Some(0));

    let human_status = run_human_command(root, &["status", "--profile", "4090"]);
    assert!(
        human_status.status.success(),
        "human status failed:\n{}",
        output_text(&human_status)
    );
    let human_text = output_text(&human_status);
    assert!(human_text.contains("comfyui-prebuilt"));
    assert!(human_text.contains("ComfyUI"));
    assert_no_secrets(&human_text, &secrets);

    // Global flags must work after the subcommand as well as before it.
    let trailing_globals = run_raw(&[
        OsString::from("profiles"),
        OsString::from("list"),
        OsString::from("--root"),
        root.as_os_str().to_os_string(),
        OsString::from("--json"),
    ]);
    assert_eq!(json_output(&trailing_globals), catalog);
}

#[test]
fn crlf_config_and_active_file_do_not_leak_carriage_returns() {
    let temp = TempDir::new("crlf-comfy");
    let root = temp.path();
    write_file(
        &root.join("conf/4090/config.env"),
        concat!(
            "\u{feff}# comment with CRLF\r\n",
            "POD_NAME=\"comfy crlf pod\"\r\n",
            "VOLUME_NAME=\"comfy crlf volume\"\r\n",
            "GPU_ID=\"NVIDIA GeForce RTX 4090\"\r\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\r\n",
            "COMFYUI_PORT=8188\r\n",
            "RUNPOD_API_KEY=\"rpa_crlf_secret\"\r\n",
        ),
    );
    write_file(&root.join(".active-conf"), "4090\r\n");

    let catalog = json_output(&run_json_command(root, &["profiles", "list"]));
    assert_eq!(catalog["active"], "4090");
    let comfy = profile(&catalog, "4090");
    assert_eq!(comfy["engine"], "ComfyUI");
    assert_eq!(comfy["pod_name"], "comfy crlf pod");
    assert_eq!(comfy["volume_name"], "comfy crlf volume");
    assert_eq!(comfy["gpu"], "NVIDIA GeForce RTX 4090");
    assert_eq!(comfy["location"], "EU-RO-1");
    assert!(!catalog.to_string().contains('\r'));

    for output in [
        run_json_command(root, &["profiles", "list"]),
        run_json_command(root, &["status", "--profile", "4090"]),
        run_json_command(root, &["doctor"]),
        run_json_command(root, &["describe"]),
    ] {
        let stdout = String::from_utf8(output.stdout).expect("stdout must be UTF-8");
        assert!(
            !stdout.contains('\r'),
            "JSON output contains a carriage return:\n{stdout}"
        );
        let parsed: Value = serde_json::from_str(&stdout).expect("valid JSON");
        assert_json_has_no_carriage_returns(&parsed);
        assert_no_secrets(&stdout, &["rpa_crlf_secret"]);
    }
}

#[test]
fn paths_with_spaces_and_unicode_are_supported() {
    let temp = TempDir::new("path-root");
    let root = temp
        .path()
        .join("Projekt Ordner mit Ümlauten und Leerzeichen");
    fs::create_dir_all(&root).expect("create nested root with spaces and unicode");

    write_file(
        &root.join("conf/4090/config.env"),
        concat!(
            "POD_NAME=\"comfy space pod\"\n",
            "VOLUME_NAME=\"comfy space volume\"\n",
            "GPU_ID=\"NVIDIA GeForce RTX 4090\"\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\n",
            "COMFYUI_PORT=8188\n",
        ),
    );
    write_file(&root.join(".active-conf"), "4090\n");

    let catalog = json_output(&run_json_command(&root, &["profiles", "list"]));
    assert_eq!(catalog["plugin"], "runpod.comfyui");
    assert_eq!(catalog["active"], "4090");
    assert_eq!(profile_ids(&catalog), vec!["4090"]);
    assert_eq!(profile(&catalog, "4090")["pod_name"], "comfy space pod");

    let status = json_output(&run_json_command(&root, &["status", "--profile", "4090"]));
    assert_eq!(status["profile"], "4090");
    assert_eq!(status["pod_name"], "comfy space pod");
    assert_eq!(status["engine"], "ComfyUI");

    let doctor = json_output(&run_json_command(&root, &["doctor"]));
    assert_eq!(doctor["ok"], true);
    assert_eq!(doctor["profiles"], 1);
    assert_eq!(doctor["active"], "4090");
}

#[test]
fn shell_syntax_in_profile_configs_is_not_executed() {
    let temp = TempDir::new("no-shell");
    let root = temp.path();
    let marker_one = root.join("marker-one");
    let marker_two = root.join("marker-two");
    let marker_three = root.join("marker-three");

    write_file(
        &root.join("conf/shell-test/config.env"),
        &format!(
            concat!(
                "POD_NAME=\"safe conf pod\"\n",
                "VOLUME_NAME=\"$(touch {m1})\"\n",
                "GPU_ID=\"$(printf pwned > {m2})\"\n",
                "DATA_CENTER_ID=\"EU-RO-1\" # $(touch {m3})\n",
                "COMFYUI_PORT=8188\n",
                "touch {m3}\n",
            ),
            m1 = shell_quote(&marker_one),
            m2 = shell_quote(&marker_two),
            m3 = shell_quote(&marker_three),
        ),
    );
    write_file(&root.join(".active-conf"), "shell-test\n");

    for args in [
        vec!["describe"],
        vec!["doctor"],
        vec!["profiles", "list"],
        vec!["status", "--profile", "shell-test"],
    ] {
        let output = run_json_command(root, &args);
        assert!(
            output.status.success(),
            "command {args:?} failed:\n{}",
            output_text(&output)
        );
    }
    let human = run_human_command(root, &["profiles", "list"]);
    assert!(
        human.status.success(),
        "human command failed:\n{}",
        output_text(&human)
    );

    for marker in [&marker_one, &marker_two, &marker_three] {
        assert!(
            !marker.exists(),
            "shell syntax in config.env was executed and created {}",
            marker.display()
        );
    }
}

#[test]
fn secret_fields_are_not_exposed_in_json_or_human_output() {
    let temp = TempDir::new("secrets");
    let root = temp.path();
    let secret_values = [
        "rpa_very_private_value",
        "hf_very_private_value",
        "sk_very_private_profile_value",
        "vllm_very_private_token",
        "strata_very_private_token",
        "db_very_private_password",
        "webhook_very_private_secret",
    ];

    write_file(
        &root.join("config.env"),
        concat!(
            "POD_NAME=\"ignored-root-secret-pod\"\n",
            "RUNPOD_API_KEY=\"rpa_very_private_value\"\n",
            "HF_TOKEN=\"hf_very_private_value\"\n",
        ),
    );
    write_file(
        &root.join("conf/private/config.env"),
        concat!(
            "POD_NAME=\"private-pod\"\n",
            "VOLUME_NAME=\"private-volume\"\n",
            "GPU_ID=\"NVIDIA GeForce RTX 4090\"\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\n",
            "COMFYUI_PORT=8188\n",
            "OPENCODE_API_KEY=\"sk_very_private_profile_value\"\n",
            "VLLM_API_KEY=\"vllm_very_private_token\"\n",
            "STRATA_API_TOKEN=\"strata_very_private_token\"\n",
            "DB_PASSWORD=\"db_very_private_password\"\n",
            "WEBHOOK_SECRET=\"webhook_very_private_secret\"\n",
            "RUNPOD_API_KEY=\"rpa_very_private_value\"\n",
            "HF_TOKEN=\"hf_very_private_value\"\n",
        ),
    );
    write_file(&root.join(".active-conf"), "private\n");

    let invocations: Vec<Vec<&str>> = vec![
        vec!["describe"],
        vec!["doctor"],
        vec!["profiles", "list"],
        vec!["status", "--profile", "private"],
    ];

    let catalog_output = run_json_command(root, &["profiles", "list"]);
    let catalog = json_output(&catalog_output);
    assert_json_has_no_secret_keys(&catalog);
    assert_no_secrets(&output_text(&catalog_output), &secret_values);
    assert_eq!(catalog["active"], "private");
    assert_eq!(profile_ids(&catalog), vec!["private"]);
    assert_eq!(profile(&catalog, "private")["pod_name"], "private-pod");

    for args in &invocations {
        let json = run_json_command(root, args);
        let text = output_text(&json);
        assert_no_secrets(&text, &secret_values);
        assert_json_has_no_secret_keys(&json_output(&json));

        let human = run_human_command(root, args);
        assert!(
            human.status.success(),
            "human invocation {args:?} failed:\n{}",
            output_text(&human)
        );
        assert_no_secrets(&output_text(&human), &secret_values);
    }
}

#[test]
fn missing_profile_fails() {
    let temp = TempDir::new("missing-profile");
    let root = temp.path().join("comfy");
    write_file(
        &root.join("conf/4090/config.env"),
        "POD_NAME=\"comfy-pod\"\nCOMFYUI_PORT=8188\n",
    );

    let output = run_json_command(&root, &["status", "--profile", "missing-profile"]);
    assert!(
        !output.status.success(),
        "missing profile unexpectedly succeeded:\n{}",
        output_text(&output)
    );
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let lower = combined.to_ascii_lowercase();
    assert!(
        lower.contains("missing-profile") && lower.contains("not found"),
        "unexpected missing-profile error:\n{combined}"
    );
}

#[test]
fn root_config_env_is_ignored() {
    let temp = TempDir::new("root-config-ignored");
    let root = temp.path();
    write_file(
        &root.join("config.env"),
        concat!(
            "POD_NAME=\"root-only-pod\"\n",
            "GPU_ID=\"NVIDIA RTX 4090\"\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\n",
            "RUNPOD_API_KEY=\"rpa_root_only_secret\"\n",
        ),
    );
    write_file(
        &root.join("conf/4090/config.env"),
        concat!(
            "POD_NAME=\"conf-pod\"\n",
            "VOLUME_NAME=\"conf-volume\"\n",
            "GPU_ID=\"NVIDIA GeForce RTX 4090\"\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\n",
            "COMFYUI_PORT=8188\n",
        ),
    );

    let catalog_output = run_json_command(root, &["profiles", "list"]);
    let catalog = json_output(&catalog_output);
    assert_no_secrets(&output_text(&catalog_output), &["rpa_root_only_secret"]);
    assert_eq!(profile_ids(&catalog), vec!["4090"]);
    assert!(
        !catalog.to_string().contains("root-only-pod"),
        "root config.env leaked into catalog: {catalog}"
    );
}

fn run_json_failure(root: &Path, args: &[&str]) -> Value {
    let output = run_json_command(root, args);
    assert!(
        !output.status.success(),
        "args {args:?} unexpectedly succeeded:\n{}",
        output_text(&output)
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "unexpected exit status for {args:?}:\n{}",
        output_text(&output)
    );
    assert!(
        output.stdout.is_empty(),
        "failure wrote to stdout for {args:?}:\n{}",
        output_text(&output)
    );
    let err = String::from_utf8_lossy(&output.stderr);
    serde_json::from_str(err.trim())
        .unwrap_or_else(|error| panic!("stderr is not JSON for {args:?} ({error}): {err:?}"))
}

fn write_workflow_fixture() -> TempDir {
    let temp = TempDir::new("workflow-comfy");
    write_file(
        &temp.path().join("conf/4090/config.env"),
        concat!(
            "POD_NAME=\"comfyui-prebuilt\"\n",
            "GPU_ID=\"NVIDIA GeForce RTX 4090\"\n",
            "VOLUME_NAME=\"comfyui-volume\"\n",
            "DATA_CENTER_ID=\"EU-RO-1\"\n",
            "VOLUME_SIZE_GB=100\n",
            "CLOUD_TYPE=\"SECURE\"\n",
            "TEMPLATE_ID=\"cw3nka7d08\"\n",
            "CONTAINER_DISK_GB=150\n",
            "POD_PORTS=\"8188/http,22/tcp\"\n",
            "COMFYUI_PORT=8188\n",
            "MODELS_MANIFEST=\"models.txt\"\n",
            "COMFYUI_MODELS_DIR=\"/workspace/models\"\n",
            "RUNPOD_API_KEY=\"rpa_comfy_workflow_secret\"\n",
            "HF_TOKEN=\"hf_comfy_workflow_secret\"\n",
            "WEBHOOK_SECRET=\"comfy_workflow_webhook_secret\"\n",
        ),
    );
    write_file(
        &temp.path().join("conf/4090/models.txt"),
        "# test manifest\n",
    );
    temp
}

#[test]
fn workflow_dry_run_validates_comfyui_offline_without_account() {
    let temp = write_workflow_fixture();
    let root = temp.path();
    let secrets = [
        "rpa_comfy_workflow_secret",
        "hf_comfy_workflow_secret",
        "comfy_workflow_webhook_secret",
    ];

    let start = json_output(&run_json_command(
        root,
        &["start", "--profile", "4090", "--dry-run"],
    ));
    assert_eq!(start["protocol"], 1);
    assert_eq!(start["plugin"], "runpod.comfyui");
    assert_eq!(start["profile"], "4090");
    assert_eq!(start["action"], "start");
    assert_eq!(start["mode"], "dry-run");
    assert_eq!(start["status"], "validated");
    assert_eq!(start["ok"], true);
    assert_eq!(start["dry_run"], true);
    assert!(start["account"].is_null());
    assert!(start["source"].is_null());
    for secret in secrets {
        assert!(!start.to_string().contains(secret));
    }

    let start_with_source = json_output(&run_json_command(
        root,
        &[
            "--dry-run",
            "start",
            "--profile",
            "4090",
            "--account",
            "missing-account",
            "--pod-id",
            "pod-123",
            "--pod-name",
            "comfyui-prebuilt",
        ],
    ));
    assert_eq!(start_with_source["account"], "missing-account");
    assert_eq!(start_with_source["source"]["pod_id"], "pod-123");
    assert_eq!(start_with_source["source"]["pod_name"], "comfyui-prebuilt");

    let human = run_human_command(root, &["start", "--profile", "4090", "--dry-run"]);
    assert!(human.status.success(), "{}", output_text(&human));
    let human_text = output_text(&human);
    assert!(human_text.contains("profile: 4090"));
    assert!(human_text.contains("action: start"));
    assert!(human_text.contains("mode: dry-run"));
    assert!(human_text.contains("status: validated"));
    assert_no_secrets(&human_text, &secrets);

    let stop = json_output(&run_json_command(
        root,
        &[
            "stop",
            "--profile",
            "4090",
            "--dry-run",
            "--pod-id",
            "pod-123",
            "--pod-name",
            "comfyui-prebuilt",
        ],
    ));
    assert_eq!(stop["action"], "stop");
    assert_eq!(stop["mode"], "dry-run");
    assert_eq!(stop["source"]["pod_id"], "pod-123");
    assert_eq!(stop["source"]["pod_name"], "comfyui-prebuilt");
    for secret in secrets {
        assert!(!stop.to_string().contains(secret));
    }

    for args in [
        vec!["stop", "--profile", "4090", "--dry-run"],
        vec![
            "stop",
            "--profile",
            "4090",
            "--dry-run",
            "--pod-id",
            "pod-123",
        ],
        vec![
            "start",
            "--profile",
            "4090",
            "--dry-run",
            "--pod-name",
            "comfyui-prebuilt",
        ],
    ] {
        let error = run_json_failure(root, &args);
        assert_eq!(error["ok"], false);
        assert_eq!(error["dry_run"], true);
        assert_eq!(error["error"]["code"], "INVALID_ARGUMENTS");
        assert!(
            error["error"]["message"]
                .as_str()
                .expect("error message")
                .contains("--pod-id")
        );
    }

    let mismatch = run_json_failure(
        root,
        &[
            "stop",
            "--profile",
            "4090",
            "--dry-run",
            "--pod-id",
            "pod-123",
            "--pod-name",
            "other-pod",
        ],
    );
    assert_eq!(mismatch["error"]["code"], "INVALID_REQUEST");

    // ComfyUI supports only start and stop; LLM-only tunnel and engine
    // switching are rejected offline as unsupported profile actions.
    let tunnel = run_json_failure(root, &["repair-tunnel", "--profile", "4090", "--dry-run"]);
    assert_eq!(tunnel["error"]["code"], "UNSUPPORTED_ACTION");

    let switch = run_json_failure(
        root,
        &[
            "switch-engine",
            "--profile",
            "4090",
            "--dry-run",
            "--pod-id",
            "pod-123",
            "--pod-name",
            "comfyui-prebuilt",
        ],
    );
    assert_eq!(switch["error"]["code"], "UNSUPPORTED_ACTION");
    assert!(
        switch["error"]["message"]
            .as_str()
            .expect("error message")
            .contains("switch-engine")
    );

    for error in [&mismatch, &tunnel, &switch] {
        assert_no_secrets(&error.to_string(), &secrets);
    }
}

#[test]
fn help_lists_supported_commands_and_options() {
    let temp = write_workflow_fixture();
    let root = temp.path();

    let help = run_human_command(root, &["--help"]);
    assert!(help.status.success(), "{}", output_text(&help));
    let help_text = output_text(&help);
    assert!(help_text.contains("start"));
    assert!(help_text.contains("stop"));
    assert!(!help_text.contains("repair-tunnel"));
    assert!(!help_text.contains("switch-engine"));
    assert!(help_text.contains("--dry-run"));
    assert!(help_text.contains("--json"));

    for command in ["start", "stop"] {
        let sub_help = run_human_command(root, &[command, "--help"]);
        assert!(sub_help.status.success(), "{}", output_text(&sub_help));
        let text = output_text(&sub_help);
        for option in [
            "--profile",
            "--account",
            "--confirm",
            "--dry-run",
            "--json",
            "--pod-id",
            "--pod-name",
        ] {
            assert!(
                text.contains(option),
                "{command} --help missing {option}:\n{text}"
            );
        }
    }
}

#[test]
fn workflow_live_requires_confirm_account_and_source_offline() {
    let temp = write_workflow_fixture();
    let root = temp.path();

    let no_confirm = run_json_failure(root, &["start", "--profile", "4090", "--account", "acct-1"]);
    assert_eq!(no_confirm["error"]["code"], "CONFIRMATION_REQUIRED");
    assert_eq!(no_confirm["dry_run"], false);

    let no_account = run_json_failure(root, &["start", "--profile", "4090", "--confirm"]);
    assert_eq!(no_account["error"]["code"], "ACCOUNT_REQUIRED");

    let stop_without_source = run_json_failure(
        root,
        &[
            "stop",
            "--profile",
            "4090",
            "--account",
            "acct-1",
            "--confirm",
        ],
    );
    assert_eq!(stop_without_source["error"]["code"], "INVALID_ARGUMENTS");

    let text = run_human_command(root, &["start", "--profile", "4090"]);
    assert!(!text.status.success());
    assert_eq!(text.status.code(), Some(1));
    assert!(text.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&text.stderr)
            .contains("error: --confirm is required for live workflow execution"),
        "unexpected stderr: {:?}",
        output_text(&text)
    );
}
