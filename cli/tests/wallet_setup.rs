//! `wallet setup`: the owner confirms the network, the asset of the wallet and, with `--amount`,
//! its amount.
mod common;

use allowit_sdk::plugins::Feature;
use common::{Mock, Rail, Sandbox, code, each_rail, stderr};

fn server_key(rail: &Rail<'_>, seed: u8) -> String {
    let keys = rail.plugin.keys();
    keys.derive(&vec![seed; keys.entropy_bytes()])
        .unwrap()
        .address()
        .to_owned()
}

/// One `wallet setup` in a sandbox with an owner key, an agent key and a trusted server, with
/// `extra` after the required arguments: the output, and the mock server for its record.
fn setup(rail: &Rail<'_>, name: &str, extra: &[&str]) -> (std::process::Output, Mock) {
    let server = server_key(rail, 1);
    let mut sandbox = Sandbox::new(name);
    let mock = Mock::new();
    sandbox.set("ALLOWIT_URL", &mock.url);
    sandbox.ok(&["--rail", rail.network, "rail", "use", rail.network]);
    sandbox.ok(&["--rail", rail.network, "rail", "trust", &mock.url, &server]);
    sandbox.ok(&["keys", "generate", "owner"]);
    sandbox.ok(&["keys", "generate", "agent"]);
    let mut arguments = vec![
        "--rpc-url",
        "http://127.0.0.1:1",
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
    ];
    arguments.extend_from_slice(extra);
    (sandbox.run(&arguments), mock)
}

/// Without `--yes` and without a terminal, the setup names its network, the asset that the owner
/// named and its amount, and asks for `--yes` before it reaches the server: nothing signs the
/// owner in before the answer. A rail that states what its setup signs gives the question, and
/// the asset that the owner named follows it. The command's own question, for a rail that states
/// nothing, names no effect on the ledger.
#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn a_setup_without_yes_names_its_network_amount_and_asset_and_reaches_no_server() {
    each_rail(Feature::OwnerSetup, |rail| {
        for (extra, terms) in [
            (
                &[
                    "--amount",
                    "20",
                    "--asset",
                    "TEST",
                    "--asset-issuer",
                    "ISSUER1",
                ][..],
                "for TEST of issuer ISSUER1 with one transaction that the owner signs, with the amount 20 for the agent's payments",
            ),
            (
                &["--amount", "20", "--asset", "OWN"][..],
                "for OWN with one transaction that the owner signs, with the amount 20 for the agent's payments",
            ),
            (
                &["--asset", "TEST", "--asset-issuer", "ISSUER1"][..],
                "for TEST of issuer ISSUER1 with one transaction that the owner signs",
            ),
        ] {
            let (output, mock) = setup(rail, "setup-confirm", extra);
            assert_eq!(code(&output), Some(2), "{}", stderr(&output));
            assert!(
                stderr(&output).contains("pass --yes"),
                "{}",
                stderr(&output)
            );
            // The rail's own question, where it states one, with the confirmed asset after it;
            // otherwise the command's, which names no effect on the ledger.
            let amount = extra.contains(&"--amount").then_some("20");
            match allowit_sdk::owner::question(
                rail.network,
                allowit_sdk::owner::Question::Setup { amount },
            ) {
                Some(asked) => {
                    let asset = terms
                        .strip_prefix("for ")
                        .and_then(|rest| rest.split(" with one transaction").next())
                        .unwrap();
                    assert!(
                        stderr(&output).contains(&format!(
                            "{asked}. The wallet's asset is {asset}: pass --yes"
                        )),
                        "{}",
                        stderr(&output)
                    );
                }
                None => {
                    for text in [&format!("on {} for", rail.network), terms] {
                        assert!(stderr(&output).contains(text), "{}", stderr(&output));
                    }
                    for word in ["fund it", "reserve", "allowance"] {
                        assert!(!stderr(&output).contains(word), "{}", stderr(&output));
                    }
                }
            }
            mock.assert_untouched();
        }
    });
}

/// A wallet is set up in one asset, and the owner names it: the command refuses a setup without
/// `--asset` before any question, also with `--yes`. Without it the setup would sign for an
/// asset that only the server chose.
#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn a_setup_without_its_asset_is_refused_before_the_question() {
    each_rail(Feature::OwnerSetup, |rail| {
        for extra in [
            &[][..],
            &["--yes"][..],
            &["--amount", "20"][..],
            &["--amount", "20", "--yes"][..],
            &["--amount", "20", "--asset-issuer", "ISSUER1"][..],
            &["--asset-issuer", "ISSUER1"][..],
        ] {
            let (output, mock) = setup(rail, "setup-no-asset", extra);
            assert_eq!(code(&output), Some(2), "{}", stderr(&output));
            assert!(stderr(&output).contains("--asset"), "{}", stderr(&output));
            assert!(
                !stderr(&output).contains("pass --yes"),
                "{}",
                stderr(&output)
            );
            mock.assert_untouched();
        }
    });
}

/// A value that could change how the question reads, such as a control character, is refused
/// before the question and is not printed.
#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn a_value_that_is_not_plain_gets_a_refusal_and_no_question() {
    each_rail(Feature::OwnerSetup, |rail| {
        for (extra, flag) in [
            (
                &["--amount", "20\u{1b}[2K", "--asset", "TEST"][..],
                "--amount takes",
            ),
            (&["--amount", ".", "--asset", "TEST"][..], "--amount takes"),
            (&["--amount", "1.", "--asset", "TEST"][..], "--amount takes"),
            (
                &["--amount", "20", "--asset", "TE\u{7}ST"][..],
                "--asset takes",
            ),
            (
                &[
                    "--amount",
                    "20",
                    "--asset",
                    "TEST",
                    "--asset-issuer",
                    "ISSUER\u{1b}[1A",
                ][..],
                "--asset-issuer takes",
            ),
        ] {
            let (output, mock) = setup(rail, "setup-plain", extra);
            assert_eq!(code(&output), Some(2), "{}", stderr(&output));
            assert!(stderr(&output).contains(flag), "{:?}", stderr(&output));
            assert!(
                !stderr(&output).contains("pass --yes")
                    && !stderr(&output).contains('\u{1b}')
                    && !stderr(&output).contains('\u{7}'),
                "{:?}",
                stderr(&output)
            );
            mock.assert_untouched();
        }
    });
}
