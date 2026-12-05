//! Terminal binding for the setup of one agent's wallet account.
use crate::{
    ctx::Ctx,
    error::{Error, Result},
    owner,
};
use allowit_sdk::owner::NativeWalletAsset;
pub(crate) const EXAMPLES: &str = "Examples:\n  allowit --rpc-url URL wallet setup --owner-key owner --origin http://localhost:5173 --agent-key agent --server ADDRESS --request-id setup-0001 --amount 20 --asset CODE --asset-issuer ISSUER --yes";
/// Set up the agent's own wallet with one owner-signed transaction and register it with the server
///
/// The wallet is the agent's own, not the owner's account. The owner can do everything alone;
/// the agent and the server pay only together. The owner names the asset of the wallet with
/// `--asset`, and the setup signs only for that asset. With `--amount`, the setup makes that
/// amount of the asset available for the agent's payments. What the transaction does for it on
/// the ledger is the selected rail's: one rail moves the amount from the owner's account into
/// the wallet, another approves it as the wallet's allowance and moves nothing. This command
/// states the rail's own words for it and asks before the owner signs. The server registers
/// the wallet from the ledger and replies with its installation ID for
/// `policy generate --installation`.
#[derive(clap::Args, Debug)]
pub(crate) struct Args {
    #[arg(long)]
    pub owner_key: String,
    /// Owner sign-in Origin admitted by the backend
    #[arg(long, env = "ALLOWIT_OWNER_ORIGIN", hide_env_values = true)]
    pub origin: String,
    #[arg(long)]
    pub agent_key: String,
    #[arg(long)]
    pub server: String,
    /// Stable workflow ID; resume with the same ID and arguments
    #[arg(long)]
    pub request_id: String,
    /// Fee per operation in the selected rail's base units
    #[arg(long, default_value = "100")]
    pub fee_per_operation: String,
    /// The amount that the setup makes available for the agent's payments, in the asset of
    /// `--asset` (decimal). The selected rail moves it into the wallet or approves it as the
    /// wallet's allowance. Without it the setup makes nothing available yet.
    #[arg(long)]
    pub amount: Option<String>,
    /// The code of the asset that the wallet holds, as the owner confirms it. The setup is
    /// refused when the server's wallet template, or a setup that this request ID signed before,
    /// names another asset.
    #[arg(long)]
    pub asset: String,
    /// The issuer of the asset of `--asset`; omit it for the network's own asset
    #[arg(long)]
    pub asset_issuer: Option<String>,
}
pub(crate) fn run(a: Args, cx: &mut Ctx) -> Result<i32> {
    // Every later error of the setup names its workflow in JSON. Only a text of the ID's form is
    // reported as one; the rail refuses any other.
    if crate::request::request_id_valid(&a.request_id) {
        cx.out.request_id = Some(a.request_id.clone());
    }
    let local = owner::load(cx, &a.owner_key)?;
    let agent = cx.key(&a.agent_key)?;
    agent.check_rail(cx.rail()?.id)?;
    let context = local.context(&a.origin);
    // The owner confirms the network, the asset and the amount, each as the owner typed it. The
    // setup signs for these values or refuses: the rail binds a request ID to its amount, and it
    // signs and resumes a setup only for the confirmed asset. Nothing is read before the
    // question, so no server chooses a word of it.
    // The rail states what its setup signs, such as an account that it creates and funds or an
    // allowance approval that moves no tokens. A rail that states nothing leaves this command's
    // question, which names no effect on the ledger. Either question names the confirmed asset.
    let amount = a.amount.as_deref().map(shown_amount).transpose()?;
    let asset = confirmed(&a.asset, a.asset_issuer.as_deref())?;
    let rail = allowit_sdk::owner::question(
        context.network,
        allowit_sdk::owner::Question::Setup { amount },
    );
    cx.confirm(&asked(context.network, &asset, amount, rail))?;
    cx.out.value(&allowit_sdk::owner::setup(
        &context,
        allowit_sdk::owner::Setup {
            agent: &agent.address,
            server: &a.server,
            request_id: &a.request_id,
            fee_per_operation: &a.fee_per_operation,
            amount,
            asset: &asset,
        },
    )?);
    Ok(0)
}
/// A value that the question shows as the owner typed it. Any other character than the ones
/// that `allowed` admits could change how the question reads, so the value is refused before
/// the question. The rail checks what the value means.
fn shown<'a>(value: &'a str, flag: &str, form: &str, allowed: fn(char) -> bool) -> Result<&'a str> {
    if value.is_empty() || value.len() > 128 || !value.chars().all(allowed) {
        return Err(Error::usage(format!("{flag} takes {form}")));
    }
    Ok(value)
}
pub(crate) fn shown_amount(amount: &str) -> Result<&str> {
    shown(
        amount,
        "--amount",
        "a decimal amount: digits and one point",
        |c| c.is_ascii_digit() || c == '.',
    )
    .and_then(|amount| {
        // A digit stands on each side of the point: "." and "1." and ".5" are no amount to show.
        let whole = |part: &str| !part.is_empty();
        let plain = match amount.split_once('.') {
            None => true,
            Some((before, after)) => whole(before) && whole(after) && !after.contains('.'),
        };
        if !plain {
            return Err(Error::usage(
                "--amount takes a decimal amount: digits and one point",
            ));
        }
        Ok(amount)
    })
}
/// The asset that the owner confirms, from `--asset` and `--asset-issuer`.
fn confirmed(asset: &str, issuer: Option<&str>) -> Result<NativeWalletAsset> {
    let letters = "ASCII letters and digits";
    Ok(NativeWalletAsset {
        symbol: shown(asset, "--asset", letters, |c| c.is_ascii_alphanumeric())?.into(),
        issuer: issuer
            .map(|issuer| {
                shown(issuer, "--asset-issuer", letters, |c| {
                    c.is_ascii_alphanumeric()
                })
            })
            .transpose()?
            .map(Into::into),
    })
}
/// The asset as a question names it: its code, and the issuer of an issued asset in full.
fn named(asset: &NativeWalletAsset) -> String {
    match &asset.issuer {
        Some(issuer) => format!("{} of issuer {issuer}", asset.symbol),
        None => asset.symbol.clone(),
    }
}
/// What the owner confirms before a setup. `rail` is the selected rail's statement of what its
/// setup signs: it names the network and the amount in the rail's words, and this command adds
/// the asset that the owner confirms for the wallet. A rail that states nothing leaves this
/// command's own [`question`].
fn asked(
    network: &str,
    asset: &NativeWalletAsset,
    amount: Option<&str>,
    rail: Option<String>,
) -> String {
    match rail {
        // A rail's statement that ends with a period gets no second one.
        Some(rail) => format!(
            "{}. The wallet's asset is {}",
            rail.trim_end_matches('.'),
            named(asset)
        ),
        None => question(network, asset, amount),
    }
}
/// The question of a setup whose rail states none: its network, the asset that the owner
/// confirms for the wallet and the amount. What the setup does on the ledger is the rail's to
/// state, so this names no transfer, reserve or approval.
fn question(network: &str, asset: &NativeWalletAsset, amount: Option<&str>) -> String {
    let asset = named(asset);
    match amount {
        Some(amount) => format!(
            "Set up this agent's wallet on {network} for {asset} with one transaction that the owner signs, with the amount {amount} for the agent's payments"
        ),
        None => format!(
            "Set up this agent's wallet on {network} for {asset} with one transaction that the owner signs"
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::{NativeWalletAsset, asked, confirmed, question, shown_amount};

    /// The owner confirms the network, the asset (the code, and the issuer of an issued asset
    /// in full) and the amount. The question states no effect on the ledger: that is the rail's.
    #[test]
    fn the_question_names_the_network_the_asset_and_the_amount_and_no_rails_effect() {
        let issued = confirmed("TEST", Some("ISSUER1")).unwrap();
        assert_eq!(
            issued,
            NativeWalletAsset {
                symbol: "TEST".into(),
                issuer: Some("ISSUER1".into()),
            }
        );
        let own = confirmed("OWN", None).unwrap();
        assert_eq!(own.issuer, None);
        let asked = [
            question("net:test", &issued, Some("20")),
            question("net:test", &own, Some("20")),
            question("net:test", &issued, None),
        ];
        assert_eq!(
            asked[0],
            "Set up this agent's wallet on net:test for TEST of issuer ISSUER1 with one transaction that the owner signs, with the amount 20 for the agent's payments"
        );
        assert_eq!(
            asked[1],
            "Set up this agent's wallet on net:test for OWN with one transaction that the owner signs, with the amount 20 for the agent's payments"
        );
        assert_eq!(
            asked[2],
            "Set up this agent's wallet on net:test for TEST of issuer ISSUER1 with one transaction that the owner signs"
        );
        for text in asked {
            for word in ["fund", "move", "transfer", "reserve", "approv", "allowance"] {
                assert!(!text.contains(word), "{text}");
            }
        }
    }
    /// A rail's statement of what its setup signs is the question, and the asset that the owner
    /// confirms follows it. Without one the command asks its own question.
    #[test]
    fn a_rails_question_is_asked_with_the_confirmed_asset() {
        let issued = confirmed("TEST", Some("ISSUER1")).unwrap();
        let own = confirmed("OWN", None).unwrap();
        assert_eq!(
            asked(
                "net:test",
                &issued,
                Some("20"),
                Some("The rail's words".into())
            ),
            "The rail's words. The wallet's asset is TEST of issuer ISSUER1"
        );
        assert_eq!(
            asked("net:test", &own, None, Some("The rail's words".into())),
            "The rail's words. The wallet's asset is OWN"
        );
        assert_eq!(
            asked("net:test", &own, None, Some("The rail's words.".into())),
            "The rail's words. The wallet's asset is OWN"
        );
        assert_eq!(
            asked("net:test", &own, Some("20"), None),
            question("net:test", &own, Some("20"))
        );
    }
    /// A value that could change how the question reads is refused, and its text is not shown.
    #[test]
    fn a_value_that_is_not_plain_is_refused_before_the_question() {
        for amount in [
            "",
            "20\u{1b}[2K",
            "20 ",
            "2,0",
            "1.2.3",
            "-1",
            "１",
            ".",
            "1.",
            ".5",
        ] {
            let refused = shown_amount(amount).unwrap_err();
            assert_eq!(
                refused.message,
                "--amount takes a decimal amount: digits and one point"
            );
        }
        assert_eq!(shown_amount("20").unwrap(), "20");
        assert_eq!(shown_amount("0.5").unwrap(), "0.5");
        for (asset, issuer, flag) in [
            ("US\u{7}DC", None, "--asset"),
            ("", None, "--asset"),
            ("US DC", None, "--asset"),
            ("USDC", Some("ISSUER\n1"), "--asset-issuer"),
            ("USDC", Some(""), "--asset-issuer"),
        ] {
            let refused = confirmed(asset, issuer).unwrap_err();
            assert_eq!(
                refused.message,
                format!("{flag} takes ASCII letters and digits")
            );
        }
    }
}
