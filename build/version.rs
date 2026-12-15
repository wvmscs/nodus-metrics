// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later

//! The version text: « <version> <commit> » (e.g. « 0.2.0 f0b46e516ff6 »). The image build
//! gives the commit in SOURCE_COMMIT; elsewhere, git gives it, or « unknown ».
//! One file for the three crates: each `Cargo.toml` says `build = "../../build/version.rs"`.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=SOURCE_COMMIT");
    // A new commit changes the text: read again when HEAD or the branch it names moves.
    // Without `.git` (image build), these files do not exist and SOURCE_COMMIT is used.
    for path in git_paths() {
        println!("cargo:rerun-if-changed={path}");
    }
    let commit = std::env::var("SOURCE_COMMIT")
        .ok()
        .filter(|c| !c.is_empty())
        .or_else(|| {
            Command::new("git")
                .args(["rev-parse", "--short=12", "HEAD"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    println!("cargo:rustc-env=NM_COMMIT={commit}");
    println!("cargo:rustc-env=NM_VERSION_TEXT={version} {commit}");
}

/// `.git/HEAD` and the file of the branch it names, when they exist.
fn git_paths() -> Vec<String> {
    let mut paths = Vec::new();
    let Ok(out) = Command::new("git")
        .args([
            "rev-parse",
            "--git-path",
            "HEAD",
            "--symbolic-full-name",
            "HEAD",
        ])
        .output()
    else {
        return paths;
    };
    if !out.status.success() {
        return paths;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    if let Some(head) = lines.next() {
        paths.push(head.to_string());
        if let Some(branch) = lines.next().filter(|b| b.starts_with("refs/")) {
            if let Ok(o) = Command::new("git")
                .args(["rev-parse", "--git-path", branch])
                .output()
            {
                if o.status.success() {
                    paths.push(String::from_utf8_lossy(&o.stdout).trim().to_string());
                }
            }
        }
    }
    paths
}
