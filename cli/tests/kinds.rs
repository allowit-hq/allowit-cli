//! Wallet kinds, server selection and typed server refusals. The four kinds,
//! their text and what each rail supports come from the SDK; a test compares
//! the CLI with the SDK and never names a vendor.
mod common;

use allowit_sdk::kinds::{WalletKind, wallet_kind, wallet_kinds};
use common::{Mock, Sandbox, code, every_rail, stderr, stdout};
use serde_json::{Value, json};

const PROMPT: &str = "Pay only my approved recipient";

fn generate<'a>(net: &'a str, kind: &'a str) -> [&'a str; 12] {
    [
        "--rail",
        net,
        "policy",
        "generate",
        "--owner-key",
        "owner",
        "--origin",
        "http://localhost:5173",
        "--kind",
        kind,
        "--new-wallet",
        PROMPT,
    ]
}

/// True when a wallet profile of the rail installs `kind`. The SDK serves a
/// generation request for a kind only through such a profile.
fn installed(net: &str, kind: WalletKind) -> bool {
    allowit_sdk::plugins::for_network(net)
        .unwrap()
        .server()
        .profiles()
        .iter()
        .any(|profile| profile.wallet_kind() == Some(kind))
}

#[test]
fn policy_kinds_lists_the_kinds_of_the_rail_as_the_sdk_describes_them() {
    every_rail(|rail| {
        let net = rail.network;
        let sandbox = Sandbox::new("kinds");
        let kinds = wallet_kinds(net).unwrap();
        assert!(!kinds.is_empty(), "{net} supports no wallet kind");
        let listed = sandbox.json(&["--rail", net, "policy", "kinds"]);
        assert_eq!(listed, serde_json::to_value(&kinds).unwrap());
        let text = sandbox.ok(&["--rail", net, "policy", "kinds"]);
        common::assert_data(&text, "policy kinds");
        assert_eq!(text.split("\n\n").count(), kinds.len());
        for (block, info) in text.split("\n\n").zip(&kinds) {
            let value = |key: &str| {
                block
                    .lines()
                    .find_map(|line| line.strip_prefix(key))
                    .map(str::trim)
                    .unwrap_or_default()
                    .to_owned()
            };
            assert_eq!(value("id "), info.id.id());
            assert_eq!(value("title "), info.title);
            assert_eq!(value("explanation "), info.explanation);
            let json = serde_json::to_value(info).unwrap();
            assert_eq!(value("enforcement "), json["enforcement"]);
            assert_eq!(value("custody "), json["custody"]);
            // Only a kind with a fixed list shows its params and their link.
            assert_eq!(value("supportedParams "), info.supported_params.join(", "));
            assert_eq!(value("paramsUrl "), info.params_url.unwrap_or_default());
        }
        assert!(!sandbox.config().exists(), "a listing created settings");
    });
}

#[test]
fn generate_help_explains_every_kind_with_the_sdk_text() {
    let sandbox = Sandbox::new("kind-help");
    let help = sandbox.ok(&["policy", "generate", "--help"]);
    assert!(help.contains("--kind <KIND>"));
    assert!(help.contains("native, simple, standard, custom"));
    for kind in WalletKind::ALL {
        let info = kind.info();
        // The recommended kind is marked, and every kind states its sellers and its fee.
        let mark = if info.recommended {
            " (recommended)"
        } else {
            ""
        };
        for line in [
            format!("{}{mark}: {}", info.title, info.explanation),
            format!("Pays: {}", info.pays),
            format!("Network fee: {}", info.fee),
        ] {
            assert!(
                help.lines().any(|l| l.trim_end().ends_with(&line)),
                "{line}"
            );
        }
        if let Some(url) = info.params_url {
            assert!(help.contains(&format!("Supported params: {url}")));
        }
    }
    assert_eq!(help.matches("(recommended)").count(), 1, "{help}");
    assert!(!help.contains("common"), "{help}");
}

#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn a_retired_or_unknown_kind_is_a_usage_error_before_any_access() {
    every_rail(|rail| {
        let net = rail.network;
        let mut sandbox = Sandbox::new("kind-guard");
        let mock = Mock::new();
        sandbox.set("ALLOWIT_URL", &mock.url);
        for kind in ["common", "Standard", "policy-wallet"] {
            let output = sandbox.run(&generate(net, kind));
            assert_eq!(code(&output), Some(2), "{kind}: {}", stderr(&output));
            assert!(
                stderr(&output).contains("native, simple, standard, custom"),
                "{}",
                stderr(&output)
            );
            assert!(output.stdout.is_empty());
        }
        // A kind that the rail does not support exits 3 and names what it does.
        let supported = wallet_kinds(net).unwrap();
        for kind in WalletKind::ALL {
            if supported.iter().any(|info| info.id == kind) {
                continue;
            }
            let output = sandbox.run(&generate(net, kind.id()));
            assert_eq!(code(&output), Some(3), "{}", stderr(&output));
            assert!(stderr(&output).contains("is not supported on"));
        }
        assert!(!sandbox.config().exists(), "input errors created settings");
        mock.assert_untouched();
    });
}

#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn an_unset_server_url_is_the_production_server_and_an_untrusted_server_has_its_own_error() {
    every_rail(|rail| {
        let net = rail.network;
        let mut sandbox = Sandbox::new("server");
        // The sandbox presets a server URL; an empty value is an unset one.
        sandbox.set("ALLOWIT_URL", "");
        sandbox.ok(&["rail", "use", net]);
        sandbox.ok(&["keys", "generate", "owner"]);
        // No ALLOWIT_URL: the server is the production origin, and the configuration says so.
        let production = allowit_sdk::config::parse_origin("").unwrap();
        assert!(production.starts_with("https://"), "{production}");
        let shown = sandbox.json(&["config", "show"]);
        assert_eq!(shown["engineUrl"], production.as_str());
        assert_eq!(shown["engineUrlSource"], "default");
        for kind in wallet_kinds(net).unwrap() {
            // A rail installs every kind that it advertises, so `--kind` is
            // never refused as a usage error for a listed kind.
            assert!(installed(net, kind.id), "{net}: {}", kind.id.id());
            // The request goes to the production origin, which this sandbox cannot reach.
            let output = sandbox.run(&generate(net, kind.id.id()));
            assert_ne!(code(&output), Some(0), "{}", stderr(&output));
            assert!(!stderr(&output).contains("ALLOWIT_URL is not set"));
        }
        let profile: Value = serde_json::from_slice(&rail.fixtures.public_profile).unwrap();
        common::public_profile_fixture(&sandbox, &profile, "http://127.0.0.1:1");
        let status = ["--rail", net, "status", "pay-0001"];
        // The production origin has no pinned identity here: the error names it.
        let output = sandbox.run(&status);
        assert_eq!(code(&output), Some(3), "{}", stderr(&output));
        assert!(
            stderr(&output).starts_with(&format!(
                "error: no trusted server key for {production} on {net}"
            )),
            "{}",
            stderr(&output)
        );
        let named = sandbox.json(&["config", "show"]);
        assert_eq!(named["engineUrlSource"], "default");
        // A URL without a pinned identity: the error names the origin and the command.
        let mock = Mock::new();
        sandbox.set("ALLOWIT_URL", &mock.url);
        let output = sandbox.run(&status);
        assert_eq!(code(&output), Some(3), "{}", stderr(&output));
        let id = profile["policyId"].as_str().unwrap();
        assert_eq!(
            stderr(&output),
            format!(
                "error: no trusted server key for {url} on {net}; run allowit wallet import --policy={id}, or allowit rail trust {url} PUBLIC_KEY\n",
                url = mock.url
            )
        );
        mock.assert_untouched();
    });
}

#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn a_typed_server_refusal_prints_the_server_code_and_reason() {
    every_rail(|rail| {
        let net = rail.network;
        let kinds = wallet_kinds(net).unwrap();
        let Some(kind) = kinds
            .iter()
            .map(|info| info.id)
            .find(|kind| installed(net, *kind))
        else {
            return;
        };
        let refused = format!("Wallet kind {kind} is not enabled on {net}");
        let reason = "This server holds no reviewed wallet code for the kind";
        for json_mode in [false, true] {
            let mut sandbox = Sandbox::new("refusal");
            let mock = Mock::new();
            sandbox.set("ALLOWIT_URL", &mock.url);
            sandbox.ok(&["rail", "use", net]);
            sandbox.ok(&["keys", "generate", "owner"]);
            let listener = mock.listener;
            let body = json!({
                "error": refused,
                "code": "wallet_kind_unsupported",
                "details": {"walletKind": kind.id(), "network": net, "reason": reason},
            });
            // The stub refuses every request of the command with the typed refusal.
            let server = std::thread::spawn(move || {
                listener.set_nonblocking(false).unwrap();
                let (mut conn, _) = listener.accept().unwrap();
                let _ = common::read_request(&mut conn);
                common::reply(&mut conn, 400, &body);
            });
            let mut args = generate(net, kind.id()).to_vec();
            if json_mode {
                args.insert(0, "--json");
            }
            let output = sandbox.run(&args);
            server.join().unwrap();
            assert!(output.stdout.is_empty(), "{}", stdout(&output));
            assert_eq!(code(&output), Some(4), "{}", stderr(&output));
            if json_mode {
                let error: Value = serde_json::from_slice(&output.stderr).unwrap();
                assert_eq!(error["error"]["api_code"], "wallet_kind_unsupported");
                assert_eq!(error["error"]["code"], "rejected");
                // The catalogue's title, the server's own text as the cause, and that text whole as
                // `detail`.
                let title = &allowit_sdk::errors::entry("wallet_kind_unsupported")
                    .unwrap()
                    .title;
                assert_eq!(error["error"]["message"], title.as_str());
                assert_eq!(error["error"]["cause"], refused.as_str());
                assert!(error["error"].get("fix").is_none());
                assert!(
                    error["error"]["detail"]
                        .as_str()
                        .unwrap()
                        .contains(&refused)
                );
                assert!(
                    error["error"]["help"]
                        .as_str()
                        .unwrap()
                        .ends_with("/help/wallet_kind_unsupported")
                );
                // The reason of the refusal details stays beside them.
                assert_eq!(error["error"]["reason"], reason);
            } else {
                let text = stderr(&output);
                let title = &allowit_sdk::errors::entry("wallet_kind_unsupported")
                    .unwrap()
                    .title;
                // The title, then the server's own text as the cause and the step, once.
                assert!(
                    text.starts_with(&format!(
                        "error: wallet_kind_unsupported: {title}\ncause: {refused}\n"
                    )),
                    "{text}"
                );
                // The reason of the details follows the cause; the help page ends it.
                assert!(
                    text.contains(&format!("\nreason: {reason}\nhelp: ")),
                    "{text}"
                );
                assert!(text.ends_with("/help/wallet_kind_unsupported\n"), "{text}");
                assert_eq!(text.matches(&refused).count(), 1, "{text}");
            }
        }
    });
}

#[test]
fn wallet_show_reports_the_kind_that_the_profile_binds() {
    every_rail(|rail| {
        let net = rail.network;
        let profile: Value = serde_json::from_slice(&rail.fixtures.public_profile).unwrap();
        let sandbox = Sandbox::new("wallet-kind");
        common::public_profile_fixture(&sandbox, &profile, "http://127.0.0.1:1");
        let expected = wallet_kind(net, &rail.fixtures.public_profile)
            .ok()
            .map(WalletKind::id);
        for command in ["wallet", "policy"] {
            let shown = sandbox.json(&["--rail", net, command, "show"]);
            assert_eq!(shown.get("walletKind").and_then(Value::as_str), expected);
            let text = sandbox.ok(&["--rail", net, command, "show"]);
            common::assert_data(&text, "show");
            assert_eq!(
                text.lines().any(|line| line.starts_with("walletKind ")),
                expected.is_some()
            );
            assert!(!text.contains("UNIT"), "{text}");
        }
    });
}

/// Runs `args` against a stub server that answers one request with `status`
/// and `body`, and returns the output and the request line of that request.
fn against_stub(
    net: &str,
    args: &[&str],
    status: u16,
    body: Value,
) -> (std::process::Output, String) {
    let mut sandbox = Sandbox::new("kinds-server");
    let mock = Mock::new();
    sandbox.set("ALLOWIT_URL", &mock.url);
    sandbox.ok(&["rail", "use", net]);
    let listener = mock.listener;
    let server = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let (head, _) = common::read_request(&mut conn);
        common::reply(&mut conn, status, &body);
        head.lines().next().unwrap_or_default().to_owned()
    });
    let output = sandbox.run(args);
    (output, server.join().unwrap())
}

#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn policy_kinds_server_lists_what_the_server_accepts_on_the_rail() {
    every_rail(|rail| {
        let net = rail.network;
        // The server accepts a subset of the kinds, in its own order.
        let offered: Vec<Value> = wallet_kinds(net)
            .unwrap()
            .into_iter()
            .rev()
            .skip(1)
            .map(|info| serde_json::to_value(info).unwrap())
            .collect();
        let body = json!({"network": net, "kinds": offered});
        let (output, request) = against_stub(
            net,
            &["--json", "policy", "kinds", "--server"],
            200,
            body.clone(),
        );
        assert_eq!(code(&output), Some(0), "{}", stderr(&output));
        assert_eq!(
            request,
            format!("GET /api/wallet-kinds?network={net} HTTP/1.1")
        );
        let listed: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(listed, Value::Array(offered.clone()));
        // With --json, stderr carries no progress line.
        assert!(output.stderr.is_empty(), "{}", stderr(&output));
        // Text prints the same kinds as data and the progress step on stderr.
        let (output, _) = against_stub(net, &["policy", "kinds", "--server"], 200, body);
        assert_eq!(code(&output), Some(0), "{}", stderr(&output));
        let text = stdout(&output);
        common::assert_data(&text, "policy kinds --server");
        for kind in &offered {
            assert!(text.contains(kind["explanation"].as_str().unwrap()));
        }
        assert_eq!(
            stderr(&output),
            "Reading the wallet kinds from the Allowit server\n"
        );
        // -q drops the progress line.
        let body = json!({"network": net, "kinds": offered});
        let (output, _) = against_stub(net, &["-q", "policy", "kinds", "--server"], 200, body);
        assert!(output.stderr.is_empty(), "{}", stderr(&output));
    });
}

#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn policy_kinds_server_refuses_an_invalid_list_and_prints_typed_refusals() {
    every_rail(|rail| {
        let net = rail.network;
        let args = ["policy", "kinds", "--server"];
        let kind = serde_json::to_value(WalletKind::Native.info()).unwrap();
        let mut retired = kind.clone();
        retired["id"] = "common".into();
        for (body, needle) in [
            (
                json!({"network": net, "kinds": [retired]}),
                "invalid wallet-kind list",
            ),
            (
                json!({"network": "other:net", "kinds": []}),
                "another network",
            ),
            (
                json!({"network": net, "kinds": [kind, kind]}),
                "more than once",
            ),
            (json!({"kinds": []}), "invalid wallet-kind list"),
        ] {
            let (output, _) = against_stub(net, &args, 200, body);
            assert_eq!(code(&output), Some(5), "{}", stderr(&output));
            assert!(output.stdout.is_empty());
            assert!(stderr(&output).contains(needle), "{}", stderr(&output));
        }
        let refusal = json!({"error": "This network is not served", "code": "network_unsupported"});
        let (output, _) = against_stub(net, &args, 400, refusal);
        assert_eq!(code(&output), Some(4), "{}", stderr(&output));
        // A code without a catalogue entry keeps the server's text and names its help page.
        let text = stderr(&output);
        let shown = text
            .find("error: network_unsupported: ")
            .map(|at| &text[at..])
            .unwrap_or_default();
        assert!(
            shown.starts_with(
                "error: network_unsupported: Allowit returned HTTP 400: This network is not served\nhelp: http://127.0.0.1:"
            ) && shown.ends_with("/help/network_unsupported\n"),
            "{text}"
        );
        let down = json!({"error": "Network unavailable", "code": "network_unavailable"});
        let (output, _) = against_stub(net, &args, 503, down);
        assert_eq!(code(&output), Some(7), "{}", stderr(&output));
    });
}

#[test]
fn wallet_show_prints_each_param_in_human_units_with_the_asset_unit() {
    every_rail(|rail| {
        let net = rail.network;
        let profile: Value = serde_json::from_slice(&rail.fixtures.public_profile).unwrap();
        let sandbox = Sandbox::new("wallet-params");
        common::public_profile_fixture(&sandbox, &profile, "http://127.0.0.1:1");
        for command in ["wallet", "policy"] {
            let shown = sandbox.json(&["--rail", net, command, "show"]);
            let text = sandbox.ok(&["--rail", net, command, "show"]);
            let stored = shown["params"].as_object().unwrap();
            let Some(display) = shown["paramsDisplay"].as_array() else {
                // A rail that does not know the asset prints the stored values.
                continue;
            };
            // JSON keeps the stored values and adds one display entry per param.
            assert_eq!(display.len(), stored.len());
            for field in display {
                let key = field["key"].as_str().unwrap();
                let value = field["value"].as_str().unwrap();
                assert!(stored.contains_key(key), "{key}");
                assert!(!field["label"].as_str().unwrap().is_empty());
                // No value carries a placeholder unit.
                assert!(!value.contains("UNIT"), "{value}");
                // Text prints the display value in place of the stored one.
                let row = text
                    .lines()
                    .find_map(|line| line.strip_prefix(&format!("params.{key} ")))
                    .unwrap_or_else(|| panic!("no params.{key} row in\n{text}"));
                assert_eq!(row.trim(), value);
                assert!(!text.contains(&format!("params.{key}.")), "{text}");
            }
        }
    });
}

/// TASK-1333: an owner command acts on the workflow that `--request-id` names. A JSON error of
/// the command holds that ID in `request_id`, so the reader resumes the same workflow. Each
/// command here is refused after its ID is read and before any key or network access.
#[test]
fn an_owner_commands_json_error_names_its_workflow_id() {
    every_rail(|rail| {
        let mut sandbox = Sandbox::new("owner-error-id");
        // A server that nothing answers.
        sandbox.set("ALLOWIT_URL", "http://127.0.0.1:9");
        let server = rail.account(13).0;
        sandbox.ok(&["rail", "use", rail.network]);
        let file = sandbox.private_file("policy.json", &json!({"id": "policy-0001"}).to_string());
        let file = file.to_str().unwrap();
        let session = |id: &'static str| {
            [
                "--owner-key",
                "owner",
                "--origin",
                "http://localhost:5173",
                "--request-id",
                id,
            ]
        };
        let commands: [(&str, Vec<&str>); 4] = [
            (
                "deploy-0001",
                [
                    &["policy", "deploy", file][..],
                    &session("deploy-0001"),
                    &["--agent-key", "agent", "--server", &server],
                    &["--fee-limit", "2000000000"],
                ]
                .concat(),
            ),
            (
                "fund-0001",
                [
                    &["policy", "fund", file][..],
                    &session("fund-0001"),
                    &["--amount", "1", "--fee-limit", "2000000000"],
                ]
                .concat(),
            ),
            (
                "activate-0001",
                [&["policy", "activate", file][..], &session("activate-0001")].concat(),
            ),
            (
                "update-0001",
                [
                    &["policy", "update", file, "payment_limit", "5"][..],
                    &session("update-0001"),
                    &["--fee-limit", "2000000000"],
                ]
                .concat(),
            ),
        ];
        for (id, command) in commands {
            // An owner command takes its wallet from the policy file: `--wallet` is refused.
            let args = [&["--json", "--wallet", "other"][..], &command].concat();
            let refused = sandbox.run(&args);
            assert_eq!(code(&refused), Some(2), "{id}: {}", stderr(&refused));
            let error: Value = serde_json::from_str(stderr(&refused).trim())
                .unwrap_or_else(|_| panic!("{id}: {}", stderr(&refused)));
            assert_eq!(error["error"]["request_id"], id, "{error}");
            assert_eq!(
                error["error"]["message"],
                "Owner commands use the explicit policy file. Omit --wallet."
            );
        }
        // An ID that is no workflow ID is not reported as one.
        let invalid = sandbox.run(&[
            "--json",
            "policy",
            "activate",
            file,
            "--owner-key",
            "owner",
            "--origin",
            "http://localhost:5173",
            "--request-id",
            "x",
        ]);
        assert_eq!(code(&invalid), Some(2), "{}", stderr(&invalid));
        let error: Value = serde_json::from_str(stderr(&invalid).trim()).unwrap();
        assert_eq!(error["error"]["request_id"], Value::Null, "{error}");
        // `wallet setup` names its workflow before anything else, so every later error holds it.
        // It reports no text of another form as a workflow ID.
        let unformed = sandbox.run(&[
            "--json",
            "--rpc-url",
            "http://127.0.0.1:9",
            "wallet",
            "setup",
            "--owner-key",
            "absent",
            "--origin",
            "http://localhost:5173",
            "--agent-key",
            "agent",
            "--server",
            &server,
            "--request-id",
            "x",
            "--asset",
            "TEST",
        ]);
        assert_ne!(code(&unformed), Some(0), "{}", stderr(&unformed));
        let error: Value = serde_json::from_str(stderr(&unformed).trim())
            .unwrap_or_else(|_| panic!("{}", stderr(&unformed)));
        assert_eq!(error["error"]["request_id"], Value::Null, "{error}");
        sandbox.ok(&["keys", "generate", "owner"]);
        sandbox.ok(&["keys", "generate", "agent"]);
        let setup = sandbox.run(&[
            "--json",
            "--rpc-url",
            "http://127.0.0.1:9",
            "wallet",
            "setup",
            "--owner-key",
            "owner",
            "--origin",
            "http://localhost:5173",
            "--agent-key",
            "agent",
            "--server",
            &server,
            "--request-id",
            "setup-0001",
            "--asset",
            "TEST",
        ]);
        assert_ne!(code(&setup), Some(0), "{}", stderr(&setup));
        let error: Value = serde_json::from_str(stderr(&setup).trim())
            .unwrap_or_else(|_| panic!("{}", stderr(&setup)));
        assert_eq!(error["error"]["request_id"], "setup-0001", "{error}");
    });
}
/// `policy deploy` reads the bound kind of the draft. A Native draft deploys the agent's own
/// account and takes no executable; a contract wallet draft without its reviewed code is refused
/// before any key or network access.
#[test]
fn a_native_draft_deploys_without_an_executable_and_a_contract_draft_needs_one() {
    every_rail(|rail| {
        let net = rail.network;
        let mut sandbox = Sandbox::new("deploy-kinds");
        // A server that nothing answers: each refusal comes before any request.
        sandbox.set("ALLOWIT_URL", "http://127.0.0.1:9");
        let server = rail.account(13).0;
        sandbox.ok(&["rail", "use", net]);
        sandbox.ok(&["rail", "trust", "http://127.0.0.1:9", &server]);
        sandbox.ok(&["keys", "generate", "owner"]);
        sandbox.ok(&["keys", "generate", "agent"]);
        let deploy_with = |kind: &str, draft: Value, extra: &[&str]| {
            let draft = sandbox.private_file(&format!("{kind}-draft.json"), &draft.to_string());
            let mut args = vec![
                "--rpc-url",
                "http://127.0.0.1:9",
                "policy",
                "deploy",
                draft.to_str().unwrap(),
                "--owner-key",
                "owner",
                "--origin",
                "http://localhost:5173",
                "--agent-key",
                "agent",
                "--server",
                &server,
                "--request-id",
                "deploy-0001",
                "--fee-limit",
                "2000000000",
            ];
            args.extend_from_slice(extra);
            sandbox.run(&args)
        };
        let deploy =
            |kind: &str| deploy_with(kind, json!({"id": "policy-0001", "walletKind": kind}), &[]);
        // The confirmation follows the kind that the CLI reads; the rail signs by the draft's
        // runtime. Each case where the two could differ is refused before any key or network
        // access, and before the owner's confirmation.
        let empty = sandbox.private_file("empty.wasm", "");
        let code_file = sandbox.private_file("wallet.wasm", "\0asm");
        let refusals = [
            // An empty file is no reviewed code, for a draft whose kind the CLI does not read too.
            (
                "unnamed",
                json!({"id": "policy-0001"}),
                &empty,
                "empty.wasm is empty: name the reviewed wallet code with --executable",
            ),
            (
                "standard",
                json!({"id": "policy-0001", "walletKind": "standard"}),
                &empty,
                "empty.wasm is empty: name the reviewed wallet code with --executable",
            ),
            // A Native draft takes no executable, an empty one or one with code.
            (
                "native",
                json!({"id": "policy-0001", "walletKind": "native"}),
                &code_file,
                "A Native wallet is an account and runs no wallet code: deploy it without --executable",
            ),
            (
                "native",
                json!({"id": "policy-0001", "walletKind": "native"}),
                &empty,
                "A Native wallet is an account and runs no wallet code: deploy it without --executable",
            ),
        ];
        for (kind, draft, file, message) in refusals {
            let refused = deploy_with(kind, draft, &["--executable", file.to_str().unwrap()]);
            assert_eq!(code(&refused), Some(2), "{}", stderr(&refused));
            assert!(stderr(&refused).contains(message), "{}", stderr(&refused));
            assert!(
                !stderr(&refused).contains("pass --yes to confirm"),
                "{}",
                stderr(&refused)
            );
        }
        // A contract wallet draft with its code reaches the contract wallet's confirmation.
        let contract_code = deploy_with(
            "standard",
            json!({"id": "policy-0001", "walletKind": "standard"}),
            &["--executable", code_file.to_str().unwrap()],
        );
        assert_eq!(code(&contract_code), Some(2), "{}", stderr(&contract_code));
        assert!(
            stderr(&contract_code).contains(
                "Deploy and fund this exact policy wallet using the owner account: pass --yes to confirm"
            ),
            "{}",
            stderr(&contract_code)
        );
        let contract = deploy("standard");
        assert_eq!(code(&contract), Some(2), "{}", stderr(&contract));
        assert!(
            stderr(&contract)
                .contains("A contract wallet deploys reviewed code: name it with --executable"),
            "{}",
            stderr(&contract)
        );
        // A Native draft reaches the owner's confirmation: the rail's own question, where it
        // states one, which names what its setup does on the ledger; otherwise the command's,
        // which names the network and no effect.
        let native = deploy("native");
        assert_eq!(code(&native), Some(2), "{}", stderr(&native));
        let asked = allowit_sdk::owner::question(
            net,
            allowit_sdk::owner::Question::NativeDeploy { amount: None },
        )
        .unwrap_or_else(|| {
            format!(
                "Set up this agent's wallet on {net} with one transaction that the owner signs and bind this exact policy to it"
            )
        });
        assert!(
            stderr(&native).contains(&format!("{asked}: pass --yes to confirm")),
            "{}",
            stderr(&native)
        );
        // With an amount the question holds that amount, as a plain decimal.
        let native_draft = || json!({"id": "policy-0001", "walletKind": "native"});
        let funded = deploy_with("native", native_draft(), &["--amount", "2.5"]);
        assert_eq!(code(&funded), Some(2), "{}", stderr(&funded));
        let asked = allowit_sdk::owner::question(
            net,
            allowit_sdk::owner::Question::NativeDeploy {
                amount: Some("2.5"),
            },
        )
        .unwrap_or_else(|| {
            format!(
                "Set up this agent's wallet on {net} with one transaction that the owner signs, with 2.5 of the wallet's asset for the agent's payments, and bind this exact policy to it"
            )
        });
        assert!(asked.contains("2.5"), "{asked}");
        assert!(
            stderr(&funded).contains(&format!("{asked}: pass --yes to confirm")),
            "{}",
            stderr(&funded)
        );
        // An amount that is no plain decimal is refused before the question and is not printed,
        // as for `wallet setup`.
        for amount in ["20\u{1b}[2K", "2,5", "1.2.3", "five", ".", "1.", ".5"] {
            let refused = deploy_with("native", native_draft(), &["--amount", amount]);
            assert_eq!(code(&refused), Some(2), "{}", stderr(&refused));
            assert!(
                stderr(&refused).contains("--amount takes a decimal amount"),
                "{:?}",
                stderr(&refused)
            );
            assert!(
                !stderr(&refused).contains("pass --yes to confirm")
                    && !stderr(&refused).contains('\u{1b}'),
                "{:?}",
                stderr(&refused)
            );
        }
    });
}

/// TASK-1157: `policy pause`, `resume`, `withdraw` and `close` are owner steps that need no
/// Allowit server. A run that cannot ask the owner, with no `--yes` and no terminal, ends
/// before any key or network access and names what the command does. With `--yes`, a policy
/// file that is no installation is refused by the rail itself before it states any transaction:
/// every registered rail builds these steps, so none answers with Core's refusal of a rail
/// without them. No command signs in to the server, whose address answers nothing here, none
/// reads the owner's RPC endpoint for a document that is no installation, and none asks for a
/// sign-in origin. The rail's own statement of each transaction, which the owner confirms
/// before the key signs, is the subject of the rail's tests.
#[test]
fn the_owner_steps_confirm_what_they_do_and_need_no_server() {
    every_rail(|rail| {
        let net = rail.network;
        let mut sandbox = Sandbox::new("owner-steps");
        sandbox.set("ALLOWIT_URL", "http://127.0.0.1:9");
        let server = rail.account(13).0;
        sandbox.ok(&["rail", "use", net]);
        sandbox.ok(&["rail", "trust", "http://127.0.0.1:9", &server]);
        sandbox.ok(&["keys", "generate", "owner"]);
        let document = sandbox.private_file("wallet.json", "{}");
        // The owner's RPC endpoint: a refusal of the document comes before any read of it. The
        // hermetic run opens no socket, so only the end-to-end run listens there and counts reads.
        let rpc = cfg!(feature = "e2e").then(Mock::new);
        let rpc_url = rpc.as_ref().map_or("http://127.0.0.1:9", |rpc| &rpc.url);
        let step = |verb: &str, extra: &[&str]| {
            let mut args = vec![
                "--rpc-url",
                rpc_url,
                "policy",
                verb,
                document.to_str().unwrap(),
                "--owner-key",
                "owner",
                "--request-id",
                "step-0001",
                "--fee-limit",
                "100000",
            ];
            args.extend_from_slice(extra);
            sandbox.run(&args)
        };
        for (verb, extra, question) in [
            (
                "pause",
                &[][..],
                "Pause this wallet with the owner key: the agent can no longer pay",
            ),
            (
                "resume",
                &[][..],
                "Resume this wallet with the owner key: the agent can pay again",
            ),
            (
                "withdraw",
                &[][..],
                "Return every spendable amount from this wallet to the owner",
            ),
            (
                "withdraw",
                &["--amount", "2.5"][..],
                "Return 2.5 of the wallet's asset from this wallet to the owner",
            ),
            (
                "close",
                &[][..],
                "Close this wallet account: everything that it holds returns to the owner",
            ),
        ] {
            let asked = step(verb, extra);
            assert_eq!(code(&asked), Some(2), "{verb}: {}", stderr(&asked));
            assert!(
                stderr(&asked).contains(&format!("{question}: pass --yes to confirm")),
                "{verb}: {}",
                stderr(&asked)
            );
            let mut confirmed = extra.to_vec();
            confirmed.push("--yes");
            let refused = step(verb, &confirmed);
            // The rail's refusal of the document: an input (2) or a configuration (3) error.
            assert!(
                matches!(code(&refused), Some(2 | 3)),
                "{verb}: {}",
                stderr(&refused)
            );
            let text = stderr(&refused);
            assert!(!text.contains("pass --yes to confirm"), "{verb}: {text}");
            assert!(!text.contains("127.0.0.1:9"), "{verb}: {text}");
            // Core's answer for a rail that has no owner step without its server.
            assert!(
                !text.contains("takes no owner step without its server"),
                "{}: {verb}: {text}",
                rail.network
            );
            if let Some(rpc) = &rpc {
                rpc.assert_untouched();
            }
        }
        // The steps take no sign-in origin: no server session exists for them.
        let origin = step("pause", &["--origin", "http://localhost:5173"]);
        assert_eq!(code(&origin), Some(2), "{}", stderr(&origin));
        assert!(stderr(&origin).contains("--origin"), "{}", stderr(&origin));
    });
}

/// The README section of one heading, up to the next heading of any level.
fn readme_section(heading: &str) -> &'static str {
    include_str!("../README.md")
        .split(&format!("{heading}\n"))
        .nth(1)
        .and_then(|rest| rest.split("\n#").next())
        .unwrap_or_else(|| panic!("cli/README.md has {heading:?}"))
}

/// An allowance wallet holds only what the owner moves into it: the setup moves no tokens, so the
/// order of commands names that deposit and its address, and `policy fund` moves its amount from
/// the owner's account with the allowance that it raises.
#[test]
fn the_readme_allowance_wallet_names_the_deposit_of_its_asset() {
    let section = readme_section("### Wallet kinds and the order of owner commands");
    let bullet = section
        .split("\n- ")
        .find(|item| item.starts_with("A Native wallet that is an allowance"))
        .expect("the section has the allowance wallet")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    for words in [
        "moves no tokens",
        "the owner deposits the asset into the wallet by a transfer",
        "the setup's output names as `wallet`",
        "or later by `policy fund`",
        "`policy fund` moves its amount from the owner's associated token account into the wallet and raises the allowance by it, in one transaction that the owner signs",
        "refused with the code `owner_balance_low` before anything is signed",
    ] {
        assert!(bullet.contains(words), "{words:?} is missing from {bullet}");
    }
}

/// A step whose result the ledger already shows is the rail's: the README does not promise that
/// every rail answers it with no transaction, and it names the refusal that a script reads.
#[test]
fn the_readme_owner_steps_name_both_answers_to_an_applied_step() {
    let text = include_str!("../README.md")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        !text.contains("A step whose result the ledger already shows signs and sends nothing"),
        "the README promises an empty step on every rail"
    );
    for words in [
        "A step whose result the ledger already shows, under a new request ID, is the rail's",
        "one rail signs and sends nothing and lists no transaction",
        "another refuses the step before anything is signed and exits non-zero with its reason",
        "A script that pauses and then withdraws reads such a refusal of the pause and still runs the withdraw",
    ] {
        assert!(text.contains(words), "{words:?} is missing");
    }
}

/// `policy fund` confirms the rail's own question before the owner signs, and the refill moves its
/// amount out of the owner's account (see the README above), so that question may not tell the owner
/// that no asset moves.
#[test]
#[ignore = "the pinned SDK still holds a rail whose refill question says that no wallet asset moves; \
            the repin to the rail that names the transfer from the owner's account removes this ignore"]
fn the_refill_question_does_not_say_that_nothing_moves() {
    every_rail(|rail| {
        let Some(asked) = allowit_sdk::owner::question(
            rail.network,
            allowit_sdk::owner::Question::Fund { amount: "2.5" },
        ) else {
            return;
        };
        assert!(asked.contains("2.5"), "{asked}");
        assert!(!asked.contains("no wallet asset moves"), "{asked}");
    });
}
