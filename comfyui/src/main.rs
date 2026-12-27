use std::process::ExitCode;

fn main() -> ExitCode {
    runpod_profile_cli::run(runpod_plugin_api::Kind::Comfyui)
}
