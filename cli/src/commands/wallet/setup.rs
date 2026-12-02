//! Terminal binding for the setup of one agent's wallet account.
use crate::{
    ctx::Ctx,
    error::{Error, Result},
    owner,
};
use allowit_sdk::owner::NativeWalletAsset;
pub(crate) const EXAMPLES: &str = "Examples:\n  allowit --rpc-url URL wallet setup --owner-key owner --origin http://localhost:5173 --agent-key agent --server ADDRESS --request-id setup-0001 --amount 20 --asset CODE --asset-issuer ISSUER --yes";
/// Create the agent's own wallet account with one owner-signed transaction and register it with the server
///
/// The wallet is a new account, not the owner's account. The owner can do everything alone;
/// the agent and the server pay only together. With `--amount`, the same transaction funds the
/// wallet for the agent's payments: the owner's account pays the amount and every reserve. The
/// owner names the asset of the amount with `--asset`, and the setup signs only for that asset. The server registers the wallet from the
/// ledger and replies with its installation ID for `policy generate --installation`.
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
    /// The amount that the setup moves into the wallet for the agent's payments, in the asset of
    /// `--asset` (decimal). The owner's account pays it in the setup transaction, so no funding
    /// step follows. Without it the wallet holds its reserve and a fee float.
    #[arg(long, requires = "asset")]
    pub amount: Option<String>,
    /// The code of the asset that the wallet holds, as the owner confirms it. The setup is
    /// refused when the server's wallet template, or a setup that this request ID signed before,
    /// names another asset. `--amount` needs it.
    #[arg(long)]
    pub asset: Option<String>,
    /// The issuer of the asset of `--asset`; omit it for the network's own asset
    #[arg(long, requires = "asset")]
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
    // The owner confirms the network, the amount and the asset, each as the owner typed it. The
    // setup signs for these values or refuses: the rail binds a request ID to its amount, and it
    // signs and resumes a setup only for the confirmed asset. Nothing is read before the
    // question, so no server chooses a word of it.
    let amount = a.amount.as_deref().map(shown_amount).transpose()?;
    let asset = confirmed(a.asset.as_deref(), a.asset_issuer.as_deref())?;
    let terms = match (asset.as_ref(), amount) {
        (Some(asset), amount) => Some((asset, amount)),
        (None, None) => None,
        (None, Some(_)) => return Err(Error::usage("--amount needs --asset")),
    };
    cx.confirm(&question(context.network, terms))?;
    cx.out.value(&allowit_sdk::owner::setup(
        &context,
        allowit_sdk::owner::Setup {
            agent: &agent.address,
            server: &a.server,
            request_id: &a.request_id,
            fee_per_operation: &a.fee_per_operation,
            amount,
            asset: asset.as_ref(),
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
fn shown_amount(amount: &str) -> Result<&str> {
    shown(
        amount,
        "--amount",
        "a decimal amount: digits and one point",
        |c| c.is_ascii_digit() || c == '.',
    )
    .and_then(|amount| {
        if amount.matches('.').count() > 1 {
            return Err(Error::usage(
                "--amount takes a decimal amount: digits and one point",
            ));
        }
        Ok(amount)
    })
}
/// The asset that the owner confirms, from `--asset` and `--asset-issuer`.
fn confirmed(asset: Option<&str>, issuer: Option<&str>) -> Result<Option<NativeWalletAsset>> {
    let letters = "ASCII letters and digits";
    let Some(asset) = asset else {
        return Ok(None);
    };
    Ok(Some(NativeWalletAsset {
        symbol: shown(asset, "--asset", letters, |c| c.is_ascii_alphanumeric())?.into(),
        issuer: issuer
            .map(|issuer| {
                shown(issuer, "--asset-issuer", letters, |c| {
                    c.is_ascii_alphanumeric()
                })
            })
            .transpose()?
            .map(Into::into),
    }))
}
/// The question of a setup: its network and, when the owner confirms an asset for the wallet,
/// that asset with the amount that the setup moves into the wallet.
fn question(network: &str, terms: Option<(&NativeWalletAsset, Option<&str>)>) -> String {
    let Some((asset, amount)) = terms else {
        return format!(
            "Create this agent's wallet account on {network} from the owner's account and set its signers"
        );
    };
    let asset = match &asset.issuer {
        Some(issuer) => format!("{} of issuer {issuer}", asset.symbol),
        None => asset.symbol.clone(),
    };
    match amount {
        Some(amount) => format!(
            "Create this agent's wallet account on {network} from the owner's account, fund it with {amount} {asset} plus the network's reserve and a fee float, and set its signers"
        ),
        None => format!(
            "Create this agent's wallet account on {network} from the owner's account to hold {asset}, and set its signers"
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::{NativeWalletAsset, confirmed, question, shown_amount};

    /// The owner confirms the network, the amount that the setup moves and its asset: the code,
    /// and the issuer of an issued asset in full.
    #[test]
    fn the_question_names_the_network_the_amount_and_the_asset() {
        let issued = confirmed(Some("TEST"), Some("ISSUER1")).unwrap().unwrap();
        assert_eq!(
            issued,
            NativeWalletAsset {
                symbol: "TEST".into(),
                issuer: Some("ISSUER1".into()),
            }
        );
        let own = confirmed(Some("OWN"), None).unwrap().unwrap();
        assert_eq!(own.issuer, None);
        assert_eq!(confirmed(None, None).unwrap(), None);
        assert_eq!(
            question("net:test", Some((&issued, Some("20")))),
            "Create this agent's wallet account on net:test from the owner's account, fund it with 20 TEST of issuer ISSUER1 plus the network's reserve and a fee float, and set its signers"
        );
        assert_eq!(
            question("net:test", Some((&own, Some("20")))),
            "Create this agent's wallet account on net:test from the owner's account, fund it with 20 OWN plus the network's reserve and a fee float, and set its signers"
        );
        assert_eq!(
            question("net:test", Some((&issued, None))),
            "Create this agent's wallet account on net:test from the owner's account to hold TEST of issuer ISSUER1, and set its signers"
        );
        assert_eq!(
            question("net:test", None),
            "Create this agent's wallet account on net:test from the owner's account and set its signers"
        );
    }
    /// A value that could change how the question reads is refused, and its text is not shown.
    #[test]
    fn a_value_that_is_not_plain_is_refused_before_the_question() {
        for amount in ["", "20\u{1b}[2K", "20 ", "2,0", "1.2.3", "-1", "１"] {
            let refused = shown_amount(amount).unwrap_err();
            assert_eq!(
                refused.message,
                "--amount takes a decimal amount: digits and one point"
            );
        }
        assert_eq!(shown_amount("20").unwrap(), "20");
        assert_eq!(shown_amount("0.5").unwrap(), "0.5");
        for (asset, issuer, flag) in [
            (Some("US\u{7}DC"), None, "--asset"),
            (Some(""), None, "--asset"),
            (Some("US DC"), None, "--asset"),
            (Some("USDC"), Some("ISSUER\n1"), "--asset-issuer"),
            (Some("USDC"), Some(""), "--asset-issuer"),
        ] {
            let refused = confirmed(asset, issuer).unwrap_err();
            assert_eq!(
                refused.message,
                format!("{flag} takes ASCII letters and digits")
            );
        }
    }
}
