//! Terminal binding for the setup of one agent's wallet account.
use crate::{ctx::Ctx, error::Result, owner};
pub(crate) const EXAMPLES: &str = "Examples:\n  allowit --rpc-url URL wallet setup --owner-key owner --origin http://localhost:5173 --agent-key agent --server ADDRESS --request-id setup-0001 --amount 20 --yes";
/// Set up the agent's own wallet with one owner-signed transaction and register it with the server
///
/// The wallet is the agent's own, not the owner's account. The owner can do everything alone;
/// the agent and the server pay only together. What the transaction does on the ledger is the
/// selected rail's: this command states it and asks before the owner signs. The server
/// registers the wallet from the ledger and replies with its installation ID for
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
    /// The amount of the installed asset (decimal) that the setup makes available for the
    /// agent's payments. How it does so is the selected rail's, stated before the owner signs.
    /// Without it the setup makes nothing available for payments yet.
    #[arg(long)]
    pub amount: Option<String>,
}
pub(crate) fn run(a: Args, cx: &mut Ctx) -> Result<i32> {
    // Every error names the request ID, also one before the setup starts: `owner-status` and a
    // safe retry take it. It is the ID as a rail's journal takes it, 1 to 128 visible ASCII
    // characters.
    if (1..=128).contains(&a.request_id.len()) && a.request_id.bytes().all(|b| b.is_ascii_graphic())
    {
        cx.out.request_id = Some(a.request_id.clone());
    }
    let local = owner::load(cx, &a.owner_key)?;
    let agent = cx.key(&a.agent_key)?;
    agent.check_rail(cx.rail()?.id)?;
    let context = local.context(&a.origin);
    // The owner confirms the network and the amount. The amount is the one that the setup signs:
    // the rail binds a request ID to its amount and refuses a retry with another one. The asset
    // is not named: the rail takes it from the server's template, or from the transaction that
    // a retried request signed before.
    // The rail states what its setup signs, such as an account that it creates and funds or an
    // allowance approval that moves no tokens. A rail that states nothing leaves this command's
    // question, which names the network and the amount and no effect on the ledger.
    let amount = a.amount.as_deref();
    let asked = allowit_sdk::owner::question(
        context.network,
        allowit_sdk::owner::Question::Setup { amount },
    )
    .unwrap_or_else(|| question(context.network, amount));
    cx.confirm(&asked)?;
    cx.out.value(&allowit_sdk::owner::setup(
        &context,
        allowit_sdk::owner::Setup {
            agent: &agent.address,
            server: &a.server,
            request_id: &a.request_id,
            fee_per_operation: &a.fee_per_operation,
            amount: a.amount.as_deref(),
        },
    )?);
    Ok(0)
}
/// The question of a setup whose rail states none: its network and its amount. What the setup
/// does on the ledger is the rail's to state, so this names no transfer, reserve or approval.
fn question(network: &str, amount: Option<&str>) -> String {
    match amount {
        Some(amount) => format!(
            "Set up this agent's wallet on {network} with one transaction that the owner signs, with {amount} of the wallet's asset for the agent's payments"
        ),
        None => format!(
            "Set up this agent's wallet on {network} with one transaction that the owner signs"
        ),
    }
}
#[cfg(test)]
mod tests {
    use super::question;

    /// Without a rail's question the owner confirms the network and the amount, and this
    /// command states no rail's effect on the ledger.
    #[test]
    fn the_question_names_the_network_and_the_amount_and_no_rails_effect() {
        let asked = [question("net:test", Some("20")), question("net:test", None)];
        assert_eq!(
            asked[0],
            "Set up this agent's wallet on net:test with one transaction that the owner signs, with 20 of the wallet's asset for the agent's payments"
        );
        assert_eq!(
            asked[1],
            "Set up this agent's wallet on net:test with one transaction that the owner signs"
        );
        for text in asked {
            for word in [
                "reserve",
                "fee float",
                "fund it",
                "account",
                "allowance",
                "Transfer",
            ] {
                assert!(!text.contains(word), "{word}: {text}");
            }
        }
    }
}
