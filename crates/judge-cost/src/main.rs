#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::{direct_report, report::direct_window};
#[cfg(not(verus_keep_ghost))]
use chrono_judge_cost::{direct_report, report::direct_window};

verus! {

pub fn dispatch<T, W, R, D>(name: Option<&str>, count: usize, window: W, report: R, delegate: D)
    -> (out: T)
    where W: FnOnce() -> T, R: FnOnce() -> T, D: FnOnce() -> T,
    requires
        count == 1 && (name matches Some(s) && s@ == "window-v1"@) ==> window.requires(()),
        count == 1 && (name matches Some(s) && s@ == "report-v1"@) ==> report.requires(()),
        count != 1 || !(name matches Some(s) && (s@ == "window-v1"@ || s@ == "report-v1"@))
            ==> delegate.requires(()),
    ensures if count == 1 && (name matches Some(s) && s@ == "window-v1"@) { window.ensures((), out) }
        else if count == 1 && (name matches Some(s) && s@ == "report-v1"@) { report.ensures((), out) }
        else { delegate.ensures((), out) },
{
    if direct_window(name, count) { return window(); }
    if direct_report(name, count) { return report(); }
    delegate()
}

/// A diagnostic write is attempted when an error is present; the report owns the exit status.
pub fn finish<F>(status: u8, diagnostic: Option<String>, write: F) -> (exit: u8)
    where F: FnOnce(String) -> bool,
    requires diagnostic is Some ==> write.requires((diagnostic.unwrap(),)),
    ensures exit == status, diagnostic is Some ==>
        exists|sent: bool| #[trigger] write.ensures((diagnostic.unwrap(),), sent),
{
    if let Some(message) = diagnostic {
        let _ = write(message);
    }
    status
}
}

#[cfg(not(verus_keep_ghost))]
use std::{
    ffi::OsStr,
    io::{self, Write},
    os::unix::process::CommandExt,
    process::{Command, ExitCode},
};

#[cfg(not(verus_keep_ghost))]
// verus-boundary 3ab96a2db36762dd028ef31e14fa127179068144f724004e1b190e48831b43fc Writes to a host-provided stream and returns the operating system write result.
pub fn write_diagnostic(output: &mut impl Write, message: String) -> bool {
    writeln!(output, "{message}").is_ok()
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary 90aa28daa456534e8c97ab0ca7d70b6a891c2423e45b7e4e9c0c6038dd331182 Bind dispatch to the OS argument vector, locked streams and Unix exec, preserving the selected exit status.
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let name = args.first().and_then(|arg| arg.to_str());
    let (status, diagnostic) = dispatch(
        name,
        args.len(),
        || {
            chrono_judge_cost::exit_report(chrono_judge_cost::report::write_window(
                io::stdin().lock(),
                io::stdout().lock(),
            ))
        },
        || {
            chrono_judge_cost::exit_report(chrono_judge_cost::report::write_report_to_fd(
                io::stdin().lock(),
                io::stdout().lock(),
            ))
        },
        || {
            let (status, program, error) =
                chrono_judge_cost::delegation_error(std::env::current_exe, |path| {
                    let request =
                        chrono_judge_cost::invocation(&path, env!("CARGO_PKG_VERSION"), &args);
                    Command::new(request.program)
                        .args(request.prefix.iter().map(|arg| match arg {
                            chrono_judge_cost::Arg::Text(t) => OsStr::new(t),
                            chrono_judge_cost::Arg::Path(p) => p.as_os_str(),
                        }))
                        .args(request.forwarded)
                        .exec()
                });
            (status, Some(format!("{program}: {error}")))
        },
    );
    finish(status, diagnostic, |message| {
        write_diagnostic(&mut io::stderr().lock(), message)
    })
    .into()
}
