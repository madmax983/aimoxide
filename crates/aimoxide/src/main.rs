//! `aimoxide`: aoloxide's `nsd` with the messenger module built in.

use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{bail, Result};
use nsd::{Nsd, NsdOptions};

const USAGE: &str = "\
Usage: aimoxide [-h] [-V] [-c] [-i|-d] -t <nsconfig.tcl> [arg ...]
       aimoxide --install-home <dir>

  -t  read config from <file> (required)
  -c  check the config file and exit
  -i  log to the server log file instead of stderr
  -d  debug mode
  -V  print the version and exit
  --install-home  create a server home with the Tcl libraries and exit

The server always runs in the foreground; run it under a supervisor.
";

fn modules() -> nsd::ModuleRegistry {
    let mut m = aoloxide::modules();
    m.register("nsaim", Arc::new(nsaim::init));
    m
}

fn run() -> Result<()> {
    let args = aoloxide::parse_args(std::env::args().skip(1)).map_err(anyhow::Error::msg)?;
    if args.help {
        print!("{USAGE}");
        return Ok(());
    }
    if args.version {
        println!(
            "aimoxide {} on {}/{}",
            env!("CARGO_PKG_VERSION"),
            nsd::global::SERVER_NAME,
            nsd::global::SERVER_VERSION
        );
        return Ok(());
    }
    if let Some(home) = &args.install_home {
        let n = aoloxide::install_home(home, false)?;
        println!("installed {n} files under {}", home.display());
        return Ok(());
    }
    if args.user.is_some() || args.group.is_some() {
        bail!("-u and -g are not supported: start aimoxide as the user it should run as");
    }
    let Some(config) = &args.config else {
        eprint!("{USAGE}");
        bail!("required -t <config> option not specified");
    };
    let mut opts = NsdOptions::from_file(config)?;
    opts.args.clone_from(&args.rest);
    opts.server.clone_from(&args.server);
    opts.log_stderr = !args.inittab;
    opts.modules = modules();
    if args.check {
        // Loading the modules checks their configuration too, not only the
        // syntax of the file.
        let server = Nsd::new(opts)?;
        server.shutdown();
        println!("config ok: {}", config.display());
        return Ok(());
    }
    let server = Nsd::new(opts)?;
    server.install_signal_handlers();
    server.start()?;
    server.wait();
    server.shutdown();
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aimoxide: {e:#}");
            ExitCode::FAILURE
        }
    }
}
