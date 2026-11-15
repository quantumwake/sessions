//! Launchers: replace this process with the resume (the CLI), or open it
//! in a new terminal window (the web UI).

use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::ports::{Launcher, ResumePlan};

/// Becomes the agent, in the session's directory. Returns only on failure.
pub struct Exec;

impl Launcher for Exec {
    fn launch(&self, plan: &ResumePlan) -> Result<()> {
        let (program, args) = plan.argv.split_first().context("empty resume command")?;
        let mut cmd = Command::new(program);
        cmd.args(args).current_dir(&plan.cwd);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            let err = cmd.exec();
            bail!("could not start {program}: {err}");
        }
        #[cfg(not(unix))]
        {
            let status = cmd.status().with_context(|| format!("could not start {program}"))?;
            std::process::exit(status.code().unwrap_or(1));
        }
    }
}

/// Opens a new terminal window running the resume. `SESSIONS_TERMINAL`
/// picks the app on macOS: `terminal` (default) or `iterm`.
pub struct TerminalWindow;

fn applescript_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

impl Launcher for TerminalWindow {
    fn launch(&self, plan: &ResumePlan) -> Result<()> {
        let line = plan.shell_line();
        if cfg!(target_os = "macos") {
            let script = match std::env::var("SESSIONS_TERMINAL").unwrap_or_default().as_str() {
                "iterm" | "iterm2" => format!(
                    "tell application \"iTerm\"\n activate\n set w to (create window with default profile)\n tell current session of w to write text {}\nend tell",
                    applescript_string(&line)
                ),
                _ => format!("tell application \"Terminal\"\n activate\n do script {}\nend tell", applescript_string(&line)),
            };
            let out = Command::new("osascript").arg("-e").arg(script).output().context("could not run osascript")?;
            if !out.status.success() {
                bail!("terminal did not open: {}", String::from_utf8_lossy(&out.stderr).trim());
            }
            return Ok(());
        }
        Command::new("x-terminal-emulator")
            .args(["-e", "sh", "-c", &format!("{line}; exec $SHELL")])
            .spawn()
            .context("no terminal to open (x-terminal-emulator); run the command yourself")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applescript_strings_escape() {
        assert_eq!(applescript_string(r#"a "b" \c"#), r#""a \"b\" \\c""#);
    }
}
