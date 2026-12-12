#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if let [mode, command @ ..] = args.as_slice()
        && mode == "--compiler-worker"
    {
        if let Err(error) = binary_asset_builder::cancellation::listen() {
            eprintln!("Could not start the compiler cancellation listener. {error}");
            return std::process::ExitCode::FAILURE;
        }
        return binary_asset_builder::cli::run(command);
    }
    binary_asset_builder::cli::run(&args)
}
