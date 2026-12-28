use crate::github::types::PullRequest;
use crate::keybindings::schema::KeyBinding;
use std::process::{ExitStatus, Stdio};
use tokio::sync::mpsc;

fn build_env(pr: &PullRequest) -> [(&'static str, String); 6] {
    [
        ("PR_BRO_URL", pr.url.clone()),
        ("PR_BRO_NUMBER", pr.number.to_string()),
        ("PR_BRO_REPO", pr.repo.clone()),
        ("PR_BRO_TITLE", pr.title.clone()),
        ("PR_BRO_AUTHOR", pr.author.clone()),
        ("PR_BRO_BRANCH", pr.branch.clone()),
    ]
}

fn shell_command(binding: &KeyBinding, pr: &PullRequest) -> std::process::Command {
    let mut cmd = std::process::Command::new("sh");
    cmd.arg("-c").arg(&binding.command).envs(build_env(pr));
    cmd
}

/// Flash message for a command that failed to start or exited non-zero; `None` on success.
pub fn failure_message(result: std::io::Result<ExitStatus>, description: &str) -> Option<String> {
    match result {
        Ok(status) if status.success() => None,
        Ok(status) => Some(format!(
            "Command failed (exit {}): {}",
            status.code().unwrap_or(-1),
            description
        )),
        Err(e) => Some(format!("Command failed to spawn: {}", e)),
    }
}

/// Spawn a shell command in its own process group, so Ctrl+C in a later interactive
/// command doesn't reach it. Failures are reported through `flash_tx`.
pub fn spawn_detached(
    binding: &KeyBinding,
    pr: &PullRequest,
    flash_tx: mpsc::UnboundedSender<String>,
) {
    let mut cmd = tokio::process::Command::from(shell_command(binding, pr));
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    cmd.process_group(0);
    let description = binding.description.clone();

    tokio::spawn(async move {
        if let Some(msg) = failure_message(cmd.status().await, &description) {
            let _ = flash_tx.send(msg);
        }
    });
}

/// Keeps Ctrl+C and Ctrl+\ in an interactive command from also killing pr-bro, which
/// shares its foreground process group. Restores the previous handlers on drop.
#[cfg(unix)]
struct InterruptGuard([(libc::c_int, libc::sighandler_t); 2]);

#[cfg(unix)]
impl InterruptGuard {
    fn new() -> Self {
        // A no-op handler rather than SIG_IGN: children inherit ignored signals,
        // but caught ones are reset to the default on exec.
        extern "C" fn noop(_: libc::c_int) {}
        let handler = noop as extern "C" fn(libc::c_int) as libc::sighandler_t;
        // SAFETY: `noop` does nothing, so it is async-signal-safe.
        Self([libc::SIGINT, libc::SIGQUIT].map(|sig| (sig, unsafe { libc::signal(sig, handler) })))
    }
}

#[cfg(unix)]
impl Drop for InterruptGuard {
    fn drop(&mut self) {
        for (sig, previous) in self.0 {
            // SAFETY: `previous` was returned by `signal` for this same signal.
            unsafe { libc::signal(sig, previous) };
        }
    }
}

/// Run a shell command synchronously, attached to the current terminal.
/// Caller must tear down and re-init the TUI around this call.
pub fn run_interactive(binding: &KeyBinding, pr: &PullRequest) -> std::io::Result<ExitStatus> {
    #[cfg(unix)]
    let _guard = InterruptGuard::new();
    shell_command(binding, pr).status()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn test_pr() -> PullRequest {
        PullRequest {
            title: "Fix bug".to_string(),
            number: 42,
            author: "alice".to_string(),
            repo: "acme/widget".to_string(),
            url: "https://github.com/acme/widget/pull/42".to_string(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            additions: 0,
            deletions: 0,
            approvals: 0,
            draft: false,
            labels: vec![],
            user_has_reviewed: false,
            filtered_size: None,
            branch: "feat/fix-bug".to_string(),
        }
    }

    #[test]
    fn env_contains_all_fields() {
        let env = std::collections::HashMap::from(build_env(&test_pr()));
        assert_eq!(env["PR_BRO_URL"], "https://github.com/acme/widget/pull/42");
        assert_eq!(env["PR_BRO_NUMBER"], "42");
        assert_eq!(env["PR_BRO_REPO"], "acme/widget");
        assert_eq!(env["PR_BRO_TITLE"], "Fix bug");
        assert_eq!(env["PR_BRO_AUTHOR"], "alice");
        assert_eq!(env["PR_BRO_BRANCH"], "feat/fix-bug");
    }

    #[cfg(unix)]
    fn binding(command: &str) -> KeyBinding {
        KeyBinding {
            key: "c".to_string(),
            description: "test".to_string(),
            command: command.to_string(),
            interactive: false,
        }
    }

    #[cfg(unix)]
    #[test]
    fn interrupt_stops_interactive_command_but_not_parent() {
        use std::os::unix::process::ExitStatusExt;
        // The first signal would kill this test process without the guard
        let status = run_interactive(
            &binding("kill -INT $PPID; sleep 0.2; kill -INT $$"),
            &test_pr(),
        )
        .unwrap();
        assert_eq!(status.signal(), Some(libc::SIGINT));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn detached_command_gets_its_own_process_group() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let check = "[ $(ps -o pgid= -p $$) -eq $$ ] && exit 3 || exit 4";
        spawn_detached(&binding(check), &test_pr(), tx);
        assert_eq!(rx.recv().await.unwrap(), "Command failed (exit 3): test");
    }
}
