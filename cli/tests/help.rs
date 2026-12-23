//! Help checks: `--help` on every command node of the built binary, hidden
//! aliases included, and a snapshot of each command group. Set
//! `ALLOWIT_UPDATE_SNAPSHOTS=1` to rewrite the files in
//! `tests/snapshots/help/` after an intended help change.
mod common;

use std::{collections::BTreeSet, path::PathBuf};

fn snapshot_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/help")
}

fn file_name(path: &[String]) -> String {
    let mut parts = vec!["allowit".to_owned()];
    parts.extend(path.iter().cloned());
    format!("{}.txt", parts.join("_"))
}

#[test]
fn data_lines_refuse_prose() {
    for prose in [
        "state: settled\nThe transfer is confirmed on chain.",
        "next: request pay-0001 stays uncertain",
        "The payment is confirmed.",
        "Request pay-0001 is uncertain.",
        "allowit: request ID; do not repeat an uncertain mutation",
    ] {
        let text = prose.to_owned();
        let refused = std::panic::catch_unwind(|| common::assert_data(&text, "prose"));
        assert!(refused.is_err(), "{prose:?} passed as data");
    }
    common::assert_data(
        "name     agent\naddress  GABC\nsource\n  fn a() {}\n",
        "data",
    );
    common::assert_data("NAME   RAIL\nagent  example:testnet\n", "table");
    common::assert_data("* CWALLET\n  COTHER\n", "list");
}

/// Help examples that run offline, in order: each must exit 0 and print
/// only data (a JSON document, Rust source, or data lines).
#[test]
fn offline_help_examples_run_and_print_only_data() {
    let sandbox = common::Sandbox::new("examples");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    std::fs::copy(
        root.join("templates/policy/src/policy.rs"),
        sandbox.work().join("policy.rs"),
    )
    .unwrap();
    // The rail that this test names in place of the examples' placeholder `RAIL`.
    let rails = sandbox.json(&["rail", "ls"]);
    let example_rail = rails
        .as_array()
        .unwrap()
        .first()
        .and_then(|rail| rail["rail"].as_str())
        .expect("the build needs a registered rail for offline key examples")
        .to_owned();
    // Every example that appears in help. No rail is selected yet, so each names the
    // placeholder and none a registered rail.
    let mut examples = BTreeSet::new();
    for path in allowit_cli::command_paths() {
        let mut args: Vec<&str> = path.iter().map(String::as_str).collect();
        args.push("--help");
        let text = String::from_utf8(sandbox.run(&args).stdout).unwrap();
        for line in text.lines().map(str::trim) {
            if !line.starts_with("allowit ") {
                continue;
            }
            assert!(!line.contains(example_rail.as_str()), "{line}");
            let words: Vec<_> = line
                .split(' ')
                .map(|w| {
                    if w == "RAIL" {
                        example_rail.as_str()
                    } else {
                        w
                    }
                })
                .collect();
            examples.insert(words.join(" "));
        }
    }
    let rail_use = format!("allowit rail use {example_rail}");
    let rail_show = format!("allowit rail show {example_rail} --json");
    let run_all = [
        "allowit rail ls",
        "allowit rail ls --json",
        rail_use.as_str(),
        "allowit rail show",
        rail_show.as_str(),
        "allowit keys generate agent",
        "allowit keys ls",
        "allowit keys ls --json",
        "allowit keys show agent",
        "allowit keys show agent --json",
        "allowit keys use agent",
        // Preparation that no example covers.
        "prepare keys generate old-agent",
        "allowit config path",
        "allowit config show",
        "allowit config show --json",
        "allowit wallet ls",
        "allowit wallet ls --json",
        "allowit history",
        "allowit history --limit 5 --json",
        "allowit policy check policy.rs",
        "allowit policy check policy.rs --kind native",
        "allowit policy kinds",
        "allowit policy kinds --json",
        "allowit keys rm old-agent --yes",
        "allowit version",
        "allowit guide",
    ];
    for example in run_all {
        if let Some(args) = example.strip_prefix("prepare ") {
            sandbox.ok(&args.split(' ').collect::<Vec<_>>());
            continue;
        }
        assert!(
            examples.contains(example),
            "{example:?} is not a help example"
        );
        let mut words = vec![];
        let mut rest = example.strip_prefix("allowit ").unwrap();
        while !rest.is_empty() {
            rest = rest.trim_start();
            let (word, next) = match rest.strip_prefix('"') {
                Some(quoted) => quoted.split_once('"').unwrap(),
                None => rest.split_once(' ').unwrap_or((rest, "")),
            };
            words.push(word);
            rest = next;
        }
        let output = sandbox.run(&words);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{example}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        if words.contains(&"--json") {
            serde_json::from_str::<serde_json::Value>(&stdout)
                .unwrap_or_else(|_| panic!("{example}: stdout is not JSON"));
        } else if !matches!(words[..], ["version"] | ["guide"]) && !words.contains(&"new") {
            common::assert_data(&stdout, example);
        }
        common::assert_data(&stderr, example);
    }
}

/// Replaces every registered rail identifier with `<rail>`, so a snapshot
/// holds no vendor name and stays the same whichever rails the SDK registers.
fn with_rail_placeholder(mut text: String) -> String {
    let mut names: Vec<&str> = allowit_sdk::routing::all()
        .iter()
        .flat_map(|rail| std::iter::once(rail.id).chain(rail.aliases.iter().copied()))
        .collect();
    // Longer names first, so an identifier that contains another stays whole.
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    for name in names {
        text = text.replace(name, "<rail>");
    }
    text
}

#[test]
fn every_help_node_matches_its_snapshot() {
    let update = std::env::var_os("ALLOWIT_UPDATE_SNAPSHOTS").is_some();
    let dir = snapshot_dir();
    if update {
        std::fs::create_dir_all(&dir).unwrap();
    }
    let sandbox = common::Sandbox::new("help");
    let paths = allowit_cli::command_paths();
    let mut expected_files = BTreeSet::new();
    let mut failures = vec![];
    for path in &paths {
        let mut args: Vec<&str> = path.iter().map(String::as_str).collect();
        args.push("--help");
        let output = sandbox.run(&args);
        let shown = format!("allowit {}", args.join(" "));
        assert_eq!(output.status.code(), Some(0), "{shown}");
        assert!(output.stderr.is_empty(), "{shown}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(!text.contains('\x1b'), "{shown} printed color");
        // Examples come first: before the commands and options. A node that
        // no rail serves has none (the unit tests check which nodes).
        if let Some(examples) = text.find("Examples:\n  ") {
            for heading in ["\nCommands:\n", "\nArguments:\n", "\nOptions:\n"] {
                if let Some(at) = text.find(heading) {
                    assert!(examples < at, "{shown}: examples after {heading:?}");
                }
            }
        }
        // Only command groups keep a snapshot: one per group catches a
        // renamed, added or removed command. Every node gets the checks above.
        if !text.contains("\nCommands:\n") {
            continue;
        }
        let text = with_rail_placeholder(text);
        let name = file_name(path);
        let file = dir.join(&name);
        expected_files.insert(name.clone());
        if update {
            std::fs::write(&file, &text).unwrap();
        } else {
            match std::fs::read_to_string(&file) {
                Ok(saved) if saved == text => {}
                Ok(_) => failures.push(format!("{shown}: differs from {name}")),
                Err(_) => failures.push(format!("{shown}: no snapshot {name}")),
            }
        }
    }
    let present: BTreeSet<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(
        !sandbox.config().exists(),
        "help created the config directory"
    );
    let stale: Vec<_> = present.difference(&expected_files).collect();
    assert!(stale.is_empty(), "stale snapshots: {stale:?}");
    assert!(
        failures.is_empty(),
        "{}\nRun ALLOWIT_UPDATE_SNAPSHOTS=1 cargo test -p allowit-cli --test help after an intended change.",
        failures.join("\n")
    );
}

#[test]
fn help_subcommand_matches_the_help_flag() {
    for path in [vec![], vec!["keys"], vec!["policy", "show"], vec!["exec"]] {
        let mut flag = path.clone();
        flag.push("--help");
        let mut sub = vec!["help"];
        sub.extend(path.iter().copied());
        let sandbox = common::Sandbox::new("help-sub");
        let a = sandbox.run(&flag);
        let b = sandbox.run(&sub);
        assert_eq!(a.status.code(), Some(0));
        assert_eq!(b.status.code(), Some(0), "{sub:?}");
        assert_eq!(a.stdout, b.stdout, "{sub:?}");
    }
}

#[test]
fn a_bare_group_prints_its_help_and_changes_nothing() {
    let sandbox = common::Sandbox::new("bare");
    for group in ["keys", "rail", "config", "wallet", "policy"] {
        let output = sandbox.run(&[group]);
        assert_eq!(output.status.code(), Some(0), "{group}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains(&format!("Usage: allowit {group}")), "{group}");
        assert!(text.contains("Commands:"), "{group}");
    }
    assert!(
        !sandbox.config().exists(),
        "a bare group created the config directory"
    );
}

#[test]
fn unknown_commands_exit_2_and_list_the_commands_at_that_level() {
    let sandbox = common::Sandbox::new("unknown");
    let output = sandbox.run(&["nope"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(
        error.contains("Commands: keys, rail, config, wallet, policy"),
        "{error}"
    );
    // A global flag's value is not read as a command name.
    let output = sandbox.run(&["--rail", "example:testnet", "policy", "mystery"]);
    assert_eq!(output.status.code(), Some(2));
    let error = String::from_utf8(output.stderr).unwrap();
    for verb in ["show", "check", "generate"] {
        assert!(error.contains(verb), "{verb}: {error}");
    }
    let output = sandbox.run(&["--json", "keys", "nope"]);
    assert_eq!(output.status.code(), Some(2));
    let error: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["error"]["code"], "usage");
    assert_eq!(error["error"]["exit"], 2);
    assert!(!sandbox.config().exists());
}

#[test]
fn version_flag_and_command_agree() {
    let sandbox = common::Sandbox::new("version");
    let flag = sandbox.run(&["--version"]);
    let command = sandbox.run(&["version"]);
    assert_eq!(flag.status.code(), Some(0));
    assert_eq!(command.status.code(), Some(0));
    let flag = String::from_utf8(flag.stdout).unwrap();
    let command = String::from_utf8(command.stdout).unwrap();
    assert!(flag.starts_with("allowit "), "{flag}");
    assert!(flag.contains(command.trim()), "{flag} / {command}");
}

#[test]
fn help_examples_follow_selection_without_creating_or_editing_settings() {
    let mut sandbox = common::Sandbox::new("help-selection");
    let rails = sandbox.json(&["rail", "ls"]);
    let ids: Vec<_> = rails
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|rail| rail["rail"].as_str())
        .collect();
    let Some(first) = ids.first().copied() else {
        return;
    };
    // rail ls creates local settings. Remove its empty directory so the help
    // assertion covers a genuinely fresh installation.
    std::fs::remove_dir_all(sandbox.config()).unwrap();
    let help = |output: std::process::Output| {
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        String::from_utf8(output.stdout).unwrap()
    };
    let first_example = format!("allowit rail use {first}");
    // Without a selection the examples name the placeholder, never a registered rail.
    let default_help = help(sandbox.run(&["rail", "use", "--help"]));
    assert!(
        default_help.contains("allowit rail use RAIL\n"),
        "{default_help}"
    );
    assert!(!default_help.contains("__ALLOWIT_EXAMPLE_RAIL__"));
    assert!(!sandbox.config().exists(), "help created settings");
    let guide = sandbox.ok(&["guide"]);
    assert!(guide.contains("`allowit rail use RAIL`"), "{guide}");
    for id in &ids {
        assert!(!default_help.contains(id), "{default_help}");
        assert!(!guide.contains(id), "{guide}");
    }
    assert!(!sandbox.config().exists(), "guide created settings");

    let selected = ids.last().copied().unwrap();
    sandbox.ok(&["rail", "use", selected]);
    let config_path = sandbox.config().join("config.toml");
    let before = std::fs::read(&config_path).unwrap();
    let current_example = format!("allowit rail use {selected}");
    let selected_help = help(sandbox.run(&["rail", "use", "--help"]));
    assert!(selected_help.contains(&current_example), "{selected_help}");
    assert!(sandbox.ok(&["guide"]).contains(&current_example));
    assert_eq!(std::fs::read(&config_path).unwrap(), before);
    assert!(!sandbox.config().join("keys").exists());
    assert!(!sandbox.config().join("secrets").exists());

    sandbox.set("ALLOWIT_RAIL", first);
    let env_help = help(sandbox.run(&["rail", "use", "--help"]));
    assert!(env_help.contains(&first_example), "{env_help}");
    let flag_help = help(sandbox.run(&["rail", "use", "--rail", selected, "--help"]));
    assert!(flag_help.contains(&current_example), "{flag_help}");
    let late_flag = help(sandbox.run(&["rail", "use", "--help", "--rail", selected]));
    assert!(late_flag.contains(&current_example), "{late_flag}");
    let subcommand_help = help(sandbox.run(&["--rail", selected, "help", "rail", "use"]));
    assert!(
        subcommand_help.contains(&current_example),
        "{subcommand_help}"
    );
    let incomplete = help(sandbox.run(&["keys", "add", "--help", "--rail", selected]));
    assert!(!incomplete.contains("__ALLOWIT_EXAMPLE_RAIL__"));
    // A help hint cannot normalize an invalid execution choice into another rail.
    let invalid = sandbox.run(&["--rail", "not-registered:network", "rail", "show"]);
    assert_eq!(invalid.status.code(), Some(2));
    assert_eq!(std::fs::read(&config_path).unwrap(), before);
}

#[test]
fn help_falls_back_for_unreadable_or_invalid_config_without_repairing_it() {
    let sandbox = common::Sandbox::new("help-config");
    let rails = sandbox.json(&["rail", "ls"]);
    if rails.as_array().unwrap().is_empty() {
        return;
    }
    let path = sandbox.config().join("config.toml");
    for text in [
        "rail = [",
        "rail = 'not-registered:network'",
        "# no selection\n",
    ] {
        std::fs::write(&path, text).unwrap();
        let output = sandbox.run(&["rail", "use", "--help"]);
        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.is_empty());
        let shown = String::from_utf8(output.stdout).unwrap();
        assert!(shown.contains("allowit rail use RAIL\n"), "{shown}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        assert_eq!(std::fs::read_dir(sandbox.config()).unwrap().count(), 1);
    }
}

#[test]
fn version_reports_this_cli_release() {
    let sandbox = common::Sandbox::new("version");
    let expected = env!("CARGO_PKG_VERSION");
    let revision = allowit_cli::REVISION;
    let line = format!("allowit {expected} ({revision})\n");
    assert_eq!(sandbox.ok(&["version"]), line);
    assert_eq!(sandbox.ok(&["--version"]), line);
    assert_eq!(
        sandbox.json(&["version"]),
        serde_json::json!({ "version": expected, "revision": revision })
    );
}

/// The revision proves the source of the binary: the short hash of the
/// commit, with `-dirty` when the tree differed from it. It is never empty.
#[test]
fn version_names_the_git_revision_of_the_build() {
    let revision = allowit_cli::REVISION;
    let hash = revision.strip_suffix("-dirty").unwrap_or(revision);
    // One word: a commit hash, `unknown` or the text of ALLOWIT_BUILD_REVISION.
    let word = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
    assert!(!hash.is_empty() && hash.bytes().all(word), "{revision}");
    let commit = hash.len() >= 12 && hash.bytes().all(|b| b.is_ascii_hexdigit());
    // This test binary and the command come from one checkout, so git
    // reports the commit that the build recorded.
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8(output.stdout).unwrap().trim().to_owned())
    };
    if commit
        && std::env::var_os("ALLOWIT_BUILD_REVISION").is_none()
        && let Some(head) = git(&["rev-parse", "--short=12", "HEAD"])
    {
        assert_eq!(hash, head);
    }
}

/// `exec --help` names exactly the operations that `rail show` reports for
/// the compiled rails.
#[test]
fn exec_help_names_only_the_operations_that_rail_show_reports() {
    let sandbox = common::Sandbox::new("exec-ops");
    let mut reported = BTreeSet::new();
    for rail in sandbox.json(&["rail", "ls"]).as_array().unwrap() {
        let show = sandbox.json(&["rail", "show", rail["rail"].as_str().unwrap()]);
        for op in show["ops"].as_array().unwrap() {
            reported.insert(op.as_str().unwrap().to_owned());
        }
    }
    let help = sandbox.ok(&["exec", "--help"]);
    let flag = "\n      --op <OP>";
    let start = help.find(flag).expect("exec help documents --op");
    let rest = &help[start + flag.len()..];
    // The description runs until the next option line.
    let op_help: String = std::iter::once(rest.lines().next().unwrap_or(""))
        .chain(
            rest.lines()
                .skip(1)
                .take_while(|line| !line.trim_start().starts_with('-')),
        )
        .collect();
    let named: BTreeSet<String> = ["transfer", "swap", "deposit", "redeem", "custom"]
        .into_iter()
        .filter(|op| op_help.contains(op))
        .map(str::to_owned)
        .collect();
    assert_eq!(named, reported, "--op help: {op_help}");
}

/// A funding outcome may not hold the policy, so the commands that read an installed wallet
/// name the outcome of its deployment or last update as their input, never a funding outcome.
#[test]
fn installed_wallet_inputs_name_the_deployment_or_update_outcome() {
    let sandbox = common::Sandbox::new("wallet-input");
    for command in [
        &["policy", "update"][..],
        &["policy", "verify"],
        &["policy", "params", "show"],
        &["policy", "export-pair"],
        &["policy", "pause"],
        &["policy", "resume"],
        &["policy", "close"],
    ] {
        let mut args = command.to_vec();
        args.push("--help");
        let help = sandbox.ok(&args);
        assert!(
            help.contains("deployment or") && !help.contains("funding"),
            "{command:?} help names a funding outcome as its input:\n{help}"
        );
    }
}
