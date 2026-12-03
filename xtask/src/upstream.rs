//! `cargo xtask upstream`: check SolidCraft upstream and prepare an isolated integration branch.
//!
//! Two modes:
//! - `check` fetches `upstream/main` (no tags), compares it with the revision recorded in
//!   `docs/OBAD-CAM-UPSTREAM.json`, prints a compact summary and lists changes that touch
//!   OBAD-CAM customization boundaries. It never changes the working tree or product `main`.
//! - `integrate` requires a clean `main`, creates `sync/upstream-<sha>`, merges `upstream/main`
//!   into it, records the new revision on that branch and runs targeted verification. It never
//!   merges into `main` and never pushes anywhere.
//!
//! The scheduled workflow runs only `check --json`; it never integrates, merges or publishes.

use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const RECORD: &str = "docs/OBAD-CAM-UPSTREAM.json";
const UPSTREAM_URL: &str = "https://github.com/tangency-labs/solidcraft";
const PRODUCT_BRANCH: &str = "main";

pub fn run(root: &Path, args: &[&str]) -> Result<(), String> {
    match args.first().copied() {
        Some("check") => check(root, args.contains(&"--json")),
        Some("integrate") => integrate(root, args),
        Some("status") => status(root),
        Some("-h" | "--help") | None => {
            println!("{}", USAGE);
            Ok(())
        }
        Some(other) => Err(format!("unknown `upstream` mode `{other}`\n\n{USAGE}")),
    }
}

const USAGE: &str = "\
usage: cargo xtask upstream <mode>

modes:
  check [--json]        fetch upstream/main, compare with the recorded integration and print
                        the new commits, a compact change summary and customization hotspots.
                        Never changes files, branches or main. --json writes one machine-readable
                        object to stdout (human summary goes to stderr).
  integrate [--branch NAME] [--jobs N] [--no-verify]
                        require a clean main, create sync/upstream-<sha>, merge upstream/main,
                        record the new revision on that branch and run targeted checks. Never
                        merges main and never pushes. On conflicts it stops and leaves the merge
                        for a person to resolve; main stays untouched.
  status                print the recorded revision and the current branch.
";

fn check(root: &Path, as_json: bool) -> Result<(), String> {
    ensure_remote(root)?;
    let record = read_record(root)?;
    let integrated = record_string(&record, "integrated_commit")?;
    let integrated_version = record_string(&record, "integrated_version").unwrap_or_else(|_| "unknown".into());
    fetch_upstream(root)?;
    let upstream = rev_parse(root, "upstream/main")?;
    let upstream_date = git_stdout(root, &["show", "-s", "--format=%cI", &upstream])?;
    let diverged = !is_ancestor(root, &integrated, &upstream)?;
    let commits = log_range(root, &integrated, "upstream/main")?;
    let files = changed_files(root, &integrated, "upstream/main")?;
    let (additions, deletions, files_changed) = shortstat(root, &integrated, "upstream/main")?;
    let latest_tag = latest_upstream_tag(root)?;
    let hotspots: Vec<Value> =
        files.iter().filter_map(|(status, file)| boundary(file).map(|reason| json!({"status": status, "file": file, "reason": reason}))).collect();
    let new_commits = commits.len();

    if as_json {
        let body = json!({
            "upstream_commit": upstream,
            "upstream_date": upstream_date,
            "integrated_commit": integrated,
            "integrated_version": integrated_version,
            "new_commits": new_commits,
            "commits": commits.iter().map(|(sha, date, subject)| json!({"sha": sha, "date": date, "subject": subject})).collect::<Vec<_>>(),
            "files_changed": files_changed,
            "additions": additions,
            "deletions": deletions,
            "latest_tag": latest_tag,
            "diverged": diverged,
            "boundary_changes": hotspots,
        });
        println!("{}", serde_json::to_string_pretty(&body).map_err(|e| e.to_string())?);
    } else {
        eprintln!("upstream:  {upstream}  {upstream_date}");
        eprintln!("integrated: {integrated}  (SolidCraft {integrated_version})");
        eprintln!("new commits: {new_commits}");
        eprintln!("files changed: {files_changed} (+{additions}/-{deletions})");
        if let Some(tag) = &latest_tag {
            eprintln!("latest upstream tag: {tag}");
        }
        if diverged {
            eprintln!("WARNING: the recorded revision is not an ancestor of upstream/main (upstream rewrote history)");
        }
        if !hotspots.is_empty() {
            eprintln!("customization hotspots ({}):", hotspots.len());
            for h in &hotspots {
                eprintln!(
                    "  - {} [{}]: {}",
                    h["file"].as_str().unwrap_or("?"),
                    h["status"].as_str().unwrap_or("?"),
                    h["reason"].as_str().unwrap_or("?")
                );
            }
        }
        if new_commits == 0 {
            eprintln!("up to date");
        } else {
            eprintln!("new commits:");
            for (sha, _, subject) in commits.iter().take(20) {
                eprintln!("  {} {}", &sha[..sha.len().min(12)], subject);
            }
            if new_commits > 20 {
                eprintln!("  ... and {} more", new_commits - 20);
            }
        }
    }
    Ok(())
}

fn integrate(root: &Path, args: &[&str]) -> Result<(), String> {
    let branch_arg = arg_value(args, "--branch");
    let jobs = arg_value(args, "--jobs").unwrap_or_else(|| "4".into());
    let verify = !args.contains(&"--no-verify");
    require_clean_main(root)?;
    ensure_remote(root)?;
    let record = read_record(root)?;
    let integrated = record_string(&record, "integrated_commit")?;
    fetch_upstream(root)?;
    let upstream = rev_parse(root, "upstream/main")?;
    if integrated == upstream {
        println!("upstream is already integrated at {}", short(&upstream));
        return Ok(());
    }
    let branch = branch_arg.unwrap_or_else(|| format!("sync/upstream-{}", short(&upstream)));
    validate_branch_name(&branch)?;
    if git_status(root, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok() {
        return Err(format!("branch `{branch}` already exists; delete it or pass --branch NAME"));
    }
    run_git(root, &["switch", "-c", &branch, PRODUCT_BRANCH])?;
    println!("created {branch} from {PRODUCT_BRANCH}");
    let message = format!("Merge upstream SolidCraft {} into OBAD-CAM", short(&upstream));
    if let Err(error) = run_git(root, &["merge", "--no-ff", "upstream/main", "-m", &message]) {
        let conflicts = git_stdout(root, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default();
        eprintln!("merge stopped without touching {PRODUCT_BRANCH}");
        if !conflicts.is_empty() {
            eprintln!("conflicted files:\n{conflicts}");
        }
        return Err(format!("{error}\nResolve the merge on `{branch}`, run the checks, then merge it into {PRODUCT_BRANCH} yourself."));
    }
    record_integration(root, &upstream)?;
    if verify {
        println!("running targeted verification with -j {jobs}");
        run_cargo(root, &["check", "--locked", "-j", &jobs, "-p", "solidcraft"])?;
        run_cargo(root, &["test", "--locked", "-j", &jobs, "-p", "solidcraft-theme"])?;
        run_cargo(root, &["test", "--locked", "-j", &jobs, "-p", "solidcraft-viewport", "app_icon"])?;
        run_cargo(root, &["xtask", "lists"])?;
        println!("verification passed");
    } else {
        println!("verification skipped (--no-verify)");
    }
    println!("{PRODUCT_BRANCH} was not changed and nothing was pushed.");
    println!("review the branch, then: git switch {PRODUCT_BRANCH}; git merge --no-ff {branch}");
    Ok(())
}

fn status(root: &Path) -> Result<(), String> {
    let record = read_record(root)?;
    let branch = git_stdout(root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    let head = rev_parse(root, "HEAD")?;
    println!("branch: {branch} {head} {}", short(&head));
    println!(
        "recorded upstream: {} ({})",
        record_string(&record, "integrated_commit")?,
        record_string(&record, "integrated_version").unwrap_or_else(|_| "unknown".into())
    );
    println!("record file: {RECORD}");
    Ok(())
}

fn record_integration(root: &Path, upstream: &str) -> Result<(), String> {
    let version = upstream_version(root, upstream)?;
    let date = git_stdout(root, &["show", "-s", "--format=%cI", upstream])?;
    let recorded_at = git_stdout(root, &["show", "-s", "--format=%cI", "HEAD"])?;
    let value = json!({
        "upstream": UPSTREAM_URL,
        "product_branch": PRODUCT_BRANCH,
        "integrated_commit": upstream,
        "integrated_version": version,
        "integrated_date": date,
        "recorded_at": recorded_at,
        "integration_tool": "cargo xtask upstream integrate",
    });
    let path = root.join(RECORD);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(&path, format!("{}\n", serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    run_git(root, &["add", RECORD])?;
    run_git(root, &["commit", "-m", &format!("Record upstream SolidCraft {} integration", short(upstream))])?;
    Ok(())
}

fn read_record(root: &Path) -> Result<Value, String> {
    let path = root.join(RECORD);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}; run `cargo xtask upstream status` after creating it", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn record_string(record: &Value, key: &str) -> Result<String, String> {
    record.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{RECORD}: missing string `{key}`"))
}

fn ensure_remote(root: &Path) -> Result<(), String> {
    git_stdout(root, &["remote", "get-url", "upstream"])
        .map_err(|_| "no `upstream` remote; add: git remote add upstream https://github.com/tangency-labs/solidcraft.git".to_string())?;
    Ok(())
}

fn fetch_upstream(root: &Path) -> Result<(), String> {
    run_git(root, &["fetch", "--quiet", "--prune", "--no-tags", "upstream", "main"])
}

fn require_clean_main(root: &Path) -> Result<(), String> {
    let branch = git_stdout(root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    if branch != PRODUCT_BRANCH {
        return Err(format!("integrate must start on `{PRODUCT_BRANCH}`, not `{branch}`"));
    }
    let dirty = git_stdout(root, &["status", "--porcelain"])?;
    if !dirty.is_empty() {
        return Err("working tree is not clean; commit or stash changes before integrating".into());
    }
    Ok(())
}

fn validate_branch_name(branch: &str) -> Result<(), String> {
    if branch.is_empty() || branch.starts_with('-') || branch.contains("..") || branch.contains(' ') || branch.contains('\\') {
        return Err(format!("invalid branch name `{branch}`"));
    }
    Ok(())
}

fn latest_upstream_tag(root: &Path) -> Result<Option<String>, String> {
    let text = git_stdout(root, &["ls-remote", "--tags", "--refs", "upstream"])?;
    let mut best: Option<(Vec<u64>, String)> = None;
    for line in text.lines() {
        let Some(reference) = line.split_whitespace().nth(1) else { continue };
        let Some(tag) = reference.strip_prefix("refs/tags/") else { continue };
        let Some(version) = tag.strip_prefix('v') else { continue };
        if version.contains('-') {
            continue;
        }
        let parts: Vec<u64> = version.split('.').map(|p| p.parse().unwrap_or(u64::MAX)).collect();
        if parts.contains(&u64::MAX) {
            continue;
        }
        if best.as_ref().is_none_or(|(current, _)| parts > *current) {
            best = Some((parts, tag.to_string()));
        }
    }
    Ok(best.map(|(_, tag)| tag))
}

fn upstream_version(root: &Path, sha: &str) -> Result<String, String> {
    let manifest = git_stdout(root, &["show", &format!("{sha}:Cargo.toml")])?;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with("version = ") {
            return Ok(line.trim_start_matches("version = ").trim_matches('"').to_string());
        }
    }
    Err(format!("{sha}: no workspace version in Cargo.toml"))
}

fn log_range(root: &Path, from: &str, to: &str) -> Result<Vec<(String, String, String)>, String> {
    let text = git_stdout(root, &["log", "--format=%H%x1f%cI%x1f%s", &format!("{from}..{to}")])?;
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\u{1f}');
            Some((parts.next()?.to_string(), parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .collect())
}

fn changed_files(root: &Path, from: &str, to: &str) -> Result<Vec<(String, String)>, String> {
    let text = git_stdout(root, &["diff", "--name-status", &format!("{from}..{to}")])?;
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(2, '\t');
            Some((parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .collect())
}

fn shortstat(root: &Path, from: &str, to: &str) -> Result<(u64, u64, u64), String> {
    let text = git_stdout(root, &["diff", "--shortstat", &format!("{from}..{to}")])?;
    let number_before = |needle: &str| -> u64 {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .windows(2)
            .find(|pair| pair[1].starts_with(needle))
            .and_then(|pair| pair[0].parse().ok())
            .unwrap_or(0)
    };
    Ok((number_before("insertion"), number_before("deletion"), number_before("file")))
}

fn boundary(file: &str) -> Option<&'static str> {
    if file == "crates/theme/src/brand.rs" {
        return Some("OBAD-CAM brand constants");
    }
    if file.starts_with("assets/platforms/windows/") {
        return Some("Windows installer identity");
    }
    if file.starts_with("packaging/windows/") {
        return Some("Windows deployment and branding gate");
    }
    if file.starts_with("assets/locales/") {
        return Some("message catalogs (OBAD-CAM update strings)");
    }
    if file.starts_with("attribution/") {
        return Some("attribution");
    }
    if file == "apps/solidcraft/src/main.rs" || file == "apps/solidcraft/build.rs" {
        return Some("application entry and Windows metadata");
    }
    if file == "crates/engine/src/recovery.rs" {
        return Some("OBAD-CAM data/cache directories");
    }
    if file == "crates/viewport/src/app_icon.rs" || file == "crates/look/src/glyphs.rs" || file.starts_with("assets/branding/obad-cam") {
        return Some("OBAD-CAM artwork");
    }
    if file == "crates/ui-egui/src/update.rs" || file == ".github/workflows/release.yml" || file == ".github/workflows/obad-upstream-check.yml" {
        return Some("update and release boundary");
    }
    if file == "Cargo.toml" || file == "README.md" || file.starts_with("docs/OBAD-CAM-") {
        return Some("OBAD-CAM product metadata or documentation");
    }
    if matches!(
        file,
        "crates/ui-egui/src/documents.rs"
            | "crates/ui-egui/src/help.rs"
            | "crates/ui-egui/src/starting.rs"
            | "crates/ui-egui/src/titlebar.rs"
            | "crates/ui-egui/src/toolbar.rs"
            | "crates/ui-egui/src/view_windows.rs"
            | "crates/ui-egui/src/home.rs"
            | "crates/ui-egui/src/view_window_drag.rs"
            | "crates/ui-egui/src/agent_chat/acp.rs"
            | "docs/book/src/guide/updates.md"
    ) {
        return Some("OBAD-CAM visible identity");
    }
    if file.starts_with("crates/look/icons/") {
        return Some("interface icon artwork (brand licence)");
    }
    None
}

fn arg_value(args: &[&str], name: &str) -> Option<String> {
    args.iter().position(|a| *a == name).and_then(|i| args.get(i + 1)).map(|s| (*s).to_string())
}

fn is_ancestor(root: &Path, ancestor: &str, descendant: &str) -> Result<bool, String> {
    let output = git_output(root, &["merge-base", "--is-ancestor", ancestor, descendant])?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(format!("git merge-base --is-ancestor failed: {}", String::from_utf8_lossy(&output.stderr))),
    }
}

fn rev_parse(root: &Path, rev: &str) -> Result<String, String> {
    git_stdout(root, &["rev-parse", rev])
}

fn git_status(root: &Path, args: &[&str]) -> Result<(), String> {
    let output = git_output(root, args)?;
    if output.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&output.stderr).trim().to_string()) }
}

fn git_stdout(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = git_output(root, args)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {} failed: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

fn git_output(root: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("git").arg("-C").arg(root).args(args).output().map_err(|e| format!("git {}: {e}", args.join(" ")))
}

fn run_git(root: &Path, args: &[&str]) -> Result<(), String> {
    eprintln!("git {}", args.join(" "));
    let status = Command::new("git").arg("-C").arg(root).args(args).status().map_err(|e| format!("git {}: {e}", args.join(" ")))?;
    if status.success() { Ok(()) } else { Err(format!("git {} exited with {status}", args.join(" "))) }
}

fn run_cargo(root: &Path, args: &[&str]) -> Result<(), String> {
    eprintln!("cargo {}", args.join(" "));
    let status = Command::new("cargo").current_dir(root).args(args).status().map_err(|e| format!("cargo {}: {e}", args.join(" ")))?;
    if status.success() { Ok(()) } else { Err(format!("cargo {} exited with {status}; {PRODUCT_BRANCH} was not changed", args.join(" "))) }
}

fn short(sha: &str) -> String {
    sha.chars().take(12).collect()
}
