// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::path::Path;
use std::process::ExitCode;

struct ArchRule {
    manifest: &'static str,
    crate_name: &'static str,
    forbidden: &'static [&'static str],
}

const ARCH_RULES: &[ArchRule] = &[ArchRule {
    manifest: "crates/kreq-core/Cargo.toml",
    crate_name: "kreq-core",
    forbidden: &["gpui", "gpui_platform", "klpod221-ui", "kreq-app"],
}];

fn find_forbidden_deps(toml_content: &str, forbidden: &[&str]) -> Vec<String> {
    let mut violations = Vec::new();
    let mut in_deps_section = false;

    for raw_line in toml_content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1];
            in_deps_section = section == "dependencies"
                || section == "dev-dependencies"
                || section == "build-dependencies"
                || section.ends_with(".dependencies")
                || section.ends_with(".dev-dependencies")
                || section.ends_with(".build-dependencies");
            continue;
        }
        if !in_deps_section {
            continue;
        }
        if let Some((key, _)) = line.split_once('=') {
            let dep_name = key.trim().trim_matches('"');
            if forbidden.contains(&dep_name) {
                violations.push(dep_name.to_string());
            }
        }
    }

    violations
}

fn check_arch() -> ExitCode {
    let mut ok = true;
    for rule in ARCH_RULES {
        let path = Path::new(rule.manifest);
        let Ok(content) = fs::read_to_string(path) else {
            eprintln!("error: could not read {}", rule.manifest);
            return ExitCode::FAILURE;
        };
        let violations = find_forbidden_deps(&content, rule.forbidden);
        if violations.is_empty() {
            println!("arch ok: {}", rule.crate_name);
        } else {
            ok = false;
            eprintln!(
                "arch violation in {}: forbidden dependencies: {}",
                rule.crate_name,
                violations.join(", ")
            );
        }
    }

    if ok {
        println!("OK");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check-arch") => check_arch(),
        _ => {
            eprintln!("Usage: cargo run -p xtask -- check-arch");
            ExitCode::FAILURE
        }
    }
}
