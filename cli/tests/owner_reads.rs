//! The owner's reads of a policy without a signature: `policy export-pair` and `policy verify`.
//! Each rail answers them with its own client; a test takes every value from the rail and the
//! SDK and never names a vendor.
mod common;

use allowit_sdk::plugins::Feature;
use common::{Mock, Sandbox, code, each_rail, stderr, stdout};

/// `policy export-pair` prints what the rail's client separates for a generated draft: the
/// placement that the server evaluates and the one that the wallet enforces. JSON is the SDK's
/// pair as it is; the text form names both placements. Nothing reads the network or the server.
#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn a_paired_export_prints_the_rails_placements_of_a_draft() {
    each_rail(Feature::PairedExport, |rail| {
        let net = rail.network;
        let mut sandbox = Sandbox::new("export-pair");
        let server = Mock::new();
        sandbox.set("ALLOWIT_URL", &server.url);
        sandbox.ok(&["rail", "use", net]);
        let generation = &rail.fixtures.owner_generation;
        let draft = generation.get("policy").unwrap_or(generation);
        let bytes = serde_json::to_vec(draft).unwrap();
        let file = sandbox.private_file("draft.json", &String::from_utf8(bytes.clone()).unwrap());
        let file = file.to_str().unwrap();
        let pair = allowit_sdk::owner::paired_export(net, &bytes)
            .unwrap_or_else(|e| panic!("{net}: {}", e.message));
        let expected = serde_json::to_value(&pair).unwrap();
        assert_eq!(
            sandbox.json(&["policy", "export-pair", file]),
            expected,
            "{net}"
        );
        let text = sandbox.ok(&["policy", "export-pair", file]);
        let row = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(&format!("{key} ")))
                .map(str::trim)
                .unwrap_or_else(|| panic!("{net}: no {key} row in\n{text}"))
                .to_owned()
        };
        assert_eq!(row("host.sourceHash"), pair.host.source_hash, "{net}");
        assert_eq!(
            row("native.walletKind"),
            pair.native.wallet_kind.id(),
            "{net}"
        );
        server.assert_untouched();
    });
}

/// `policy verify` reaches the rail's own client: a document that is no installation is refused
/// by the rail before it reads the owner's RPC endpoint, and no rail answers with Core's refusal
/// of a rail that does not verify an installation.
#[test]
#[cfg_attr(not(feature = "e2e"), ignore = "end-to-end: run with --features e2e")]
fn a_verification_of_a_document_that_is_no_installation_is_the_rails_refusal() {
    each_rail(Feature::Verify, |rail| {
        let net = rail.network;
        let mut sandbox = Sandbox::new("verify");
        sandbox.set("ALLOWIT_URL", "http://127.0.0.1:9");
        sandbox.ok(&["rail", "use", net]);
        sandbox.ok(&["rail", "trust", "http://127.0.0.1:9", &rail.account(13).0]);
        sandbox.ok(&["keys", "generate", "owner"]);
        let rpc = Mock::new();
        for document in ["{}", r#"{"id": "policy-0001"}"#] {
            let file = sandbox.private_file("wallet.json", document);
            let refused = sandbox.run(&[
                "--rpc-url",
                &rpc.url,
                "policy",
                "verify",
                file.to_str().unwrap(),
                "--owner-key",
                "owner",
            ]);
            let text = stderr(&refused);
            assert!(matches!(code(&refused), Some(2 | 3)), "{net}: {text}");
            assert!(stdout(&refused).is_empty(), "{net}: {text}");
            assert!(
                !text.contains("does not verify an installation on the ledger"),
                "{net}: {text}"
            );
            rpc.assert_untouched();
        }
    });
}
