//! Terminal bindings for shared owner workflows. Native validation belongs to the selected capability.
use crate::{
    ctx::{Ctx, read_input},
    error::{Error, Result},
    owner,
};
use allowit_sdk::owner as shared;
use std::path::PathBuf;
pub(crate) const EXAMPLES: &str = "Examples:\n  allowit --rpc-url URL policy deploy draft.json --owner-key owner --origin http://localhost:5173 --agent-key agent --server ADDRESS --executable wallet.code --amount 10 --request-id deploy-0001 --fee-limit 2000000000 --yes\n  allowit --rpc-url URL policy deploy native-draft.json --owner-key owner --origin http://localhost:5173 --agent-key agent --server ADDRESS --amount 10 --request-id deploy-0002 --fee-limit 2000000000 --yes";
#[derive(clap::Args, Debug)]
pub(crate) struct Session {
    /// Named local owner key, independent of the selected agent key
    #[arg(long)]
    pub owner_key: String,
    /// Owner sign-in Origin admitted by the backend
    #[arg(long, env = "ALLOWIT_OWNER_ORIGIN", hide_env_values = true)]
    pub origin: String,
    /// Stable workflow ID; resume with the same ID and arguments
    #[arg(long)]
    pub request_id: String,
}
#[derive(clap::Args, Debug)]
pub(crate) struct Deploy {
    /// Generated public policy draft
    pub policy_file: PathBuf,
    #[command(flatten)]
    pub session: Session,
    /// Explicit named agent key; agent selection does not change
    #[arg(long)]
    pub agent_key: String,
    /// Independent server signing address
    #[arg(long)]
    pub server: String,
    /// Reviewed executable of a contract wallet; a Native wallet is an account and takes none
    #[arg(long)]
    pub executable: Option<PathBuf>,
    /// Total fee ceiling in the selected rail's base units
    #[arg(long)]
    pub fee_limit: String,
    /// Positive decimal amount of the installed asset that the deployment moves into the wallet
    #[arg(long)]
    pub amount: Option<String>,
    /// Positive decimal amount of the network's fee asset that the deployment moves into a wallet
    /// of another asset, from which the wallet repays network fees
    #[arg(long)]
    pub fee_asset_amount: Option<String>,
}
#[derive(clap::Args, Debug)]
pub(crate) struct Fund {
    /// Public selection from deployment
    pub policy_file: PathBuf,
    #[command(flatten)]
    pub session: Session,
    /// Positive decimal amount of the installed asset
    #[arg(long)]
    pub amount: String,
    /// Total fee ceiling in the selected rail's base units
    #[arg(long)]
    pub fee_limit: String,
}
#[derive(clap::Args, Debug)]
pub(crate) struct Activate {
    /// Public deployment selection or generated account policy draft
    pub policy_file: PathBuf,
    #[command(flatten)]
    pub session: Session,
    /// Named agent key when the draft has no deployment selection
    #[arg(long, requires = "server")]
    pub agent_key: Option<String>,
    /// Independent server address when the draft has no deployment selection
    #[arg(long, requires = "agent_key")]
    pub server: Option<String>,
}
#[derive(clap::Args, Debug)]
pub(crate) struct Export {
    /// Public selection from activation
    pub policy_file: PathBuf,
    /// Named local owner key
    #[arg(long)]
    pub owner_key: String,
    /// Owner sign-in Origin admitted by the backend
    #[arg(long, env = "ALLOWIT_OWNER_ORIGIN", hide_env_values = true)]
    pub origin: String,
    /// Completed local activation ID
    #[arg(long)]
    pub activation_id: String,
}
/// One owner step on an installed wallet with the owner's key and RPC endpoint alone
#[derive(clap::Args, Debug)]
pub(crate) struct Step {
    /// Public selection from deployment, funding or an update
    pub policy_file: PathBuf,
    /// Named local owner key, independent of the selected agent key
    #[arg(long)]
    pub owner_key: String,
    /// Stable workflow ID; resume with the same ID and arguments
    #[arg(long)]
    pub request_id: String,
    /// Fee ceiling of each transaction in the selected rail's base units
    #[arg(long)]
    pub fee_limit: String,
}
#[derive(clap::Args, Debug)]
pub(crate) struct Withdraw {
    #[command(flatten)]
    pub step: Step,
    /// Positive decimal amount of the installed asset; without it, every spendable amount returns
    #[arg(long)]
    pub amount: Option<String>,
}
pub(crate) const STEP_EXAMPLES: &str = "Examples:\n  allowit --rpc-url URL policy pause wallet.json --owner-key owner --request-id pause-0001 --fee-limit 100000 --yes\n  allowit --rpc-url URL policy withdraw wallet.json --owner-key owner --request-id return-0001 --fee-limit 100000 --yes";
/// What an owner step does, for a run that cannot ask the owner: it has no `--yes` and no
/// terminal. The rail states each transaction itself before the key signs it.
fn step_question(action: &shared::WalletStepAction<'_>) -> String {
    match action {
        shared::WalletStepAction::Pause => {
            "Pause this wallet with the owner key: the agent can no longer pay".into()
        }
        shared::WalletStepAction::Resume => {
            "Resume this wallet with the owner key: the agent can pay again".into()
        }
        shared::WalletStepAction::Withdraw { amount: None } => {
            "Return every spendable amount from this wallet to the owner".into()
        }
        shared::WalletStepAction::Withdraw {
            amount: Some(amount),
        } => format!("Return {amount} of the wallet's asset from this wallet to the owner"),
        shared::WalletStepAction::Close => {
            "Close this wallet account: everything that it holds returns to the owner".into()
        }
    }
}
/// Run one owner step. The rail builds it from the policy file and the RPC endpoint and states
/// each transaction: its network, its wallet, the keys that it adds or removes, its amount and
/// who receives it. The owner confirms that statement, the owner key signs the transaction, and
/// the rail sends it to the network. `--yes` confirms each statement, which stderr shows
/// without `-q`.
/// Nothing asks the Allowit server: the server key that `rail trust` pinned is read from the
/// local settings only, to check the policy file against it.
fn step(a: &Step, action: shared::WalletStepAction<'_>, cx: &mut Ctx) -> Result<i32> {
    check(cx, &a.request_id)?;
    // A run that cannot ask ends here, before any key or network access.
    cx.can_confirm(&step_question(&action))?;
    let local = owner::load(cx, &a.owner_key)?;
    let document = read_input(&a.policy_file)?;
    let network = cx.rail()?.id;
    let asking = std::cell::RefCell::new(&mut *cx);
    let out = shared::wallet_step(
        &local.context(""),
        shared::WalletStep {
            document: &document,
            action,
            request_id: &a.request_id,
            fee_limit: &a.fee_limit,
            confirm: &|statement| {
                let mut cx = asking.borrow_mut();
                if cx.global.yes {
                    // The owner agreed before the run: the statement is this run's record.
                    cx.out.progress(statement);
                    crate::flush_stderr(&mut cx.out.stderr);
                }
                cx.confirm(statement)
            },
        },
    )?;
    crate::receipt::show_owner(&mut cx.out, network, out);
    Ok(0)
}
pub(crate) fn pause(a: Step, cx: &mut Ctx) -> Result<i32> {
    step(&a, shared::WalletStepAction::Pause, cx)
}
pub(crate) fn resume(a: Step, cx: &mut Ctx) -> Result<i32> {
    step(&a, shared::WalletStepAction::Resume, cx)
}
pub(crate) fn withdraw(a: Withdraw, cx: &mut Ctx) -> Result<i32> {
    let action = shared::WalletStepAction::Withdraw {
        amount: a.amount.as_deref(),
    };
    step(&a.step, action, cx)
}
pub(crate) fn close(a: Step, cx: &mut Ctx) -> Result<i32> {
    step(&a, shared::WalletStepAction::Close, cx)
}
/// Admit the workflow ID of an owner command. Every later error of the command names that ID in
/// its JSON form (`request_id`), so the reader resumes the same workflow.
pub(crate) fn check(cx: &mut Ctx, id: &str) -> Result<()> {
    if !crate::request::request_id_valid(id) {
        return Err(Error::usage("Invalid owner workflow ID"));
    }
    cx.out.request_id = Some(id.to_owned());
    if cx.global.wallet_flag {
        return Err(Error::usage(
            "Owner commands use the explicit policy file. Omit --wallet.",
        ));
    }
    Ok(())
}
/// The question of a deployment whose rail states none. A Native deployment sets the agent's
/// wallet up with one owner transaction and binds the policy to it: the owner confirms the
/// network and the amount. What that transaction does on the ledger is the rail's to state.
fn deploy_question(native: bool, network: &str, amount: Option<&str>) -> String {
    if !native {
        return "Deploy and fund this exact policy wallet using the owner account".into();
    }
    let with = match amount {
        Some(amount) => format!(", with {amount} of the wallet's asset for the agent's payments,"),
        None => String::new(),
    };
    format!(
        "Set up this agent's wallet on {network} with one transaction that the owner signs{with} and bind this exact policy to it"
    )
}
pub(crate) fn deploy(a: Deploy, cx: &mut Ctx) -> Result<i32> {
    check(cx, &a.session.request_id)?;
    // An error names the request ID too: `owner-status` and a safe retry take it.
    cx.out.request_id = Some(a.session.request_id.clone());
    let local = owner::load(cx, &a.session.owner_key)?;
    let agent = cx.key(&a.agent_key)?;
    agent.check_rail(cx.rail()?.id)?;
    let draft = read_input(&a.policy_file)?;
    // A Native wallet is the agent's own account: its deployment creates and funds the account
    // and binds the draft to it, and the rail refuses an executable for it.
    let native = serde_json::from_slice::<serde_json::Value>(&draft)
        .ok()
        .and_then(|draft| allowit_sdk::generation::wallet_kind_of(&draft))
        == Some(allowit_sdk::generation::WalletKind::Native);
    // The confirmation follows the draft's kind as this command reads it; the rail signs by the
    // kind of the draft's runtime. Each case where the two could differ is refused before a key,
    // the network or the confirmation, so the owner never confirms one action and signs another:
    // - a Native draft takes no executable: a draft whose runtime is a contract wallet then
    //   reaches the rail without code, which the rail refuses before anything is signed;
    // - a contract wallet draft takes a non-empty executable: a draft whose runtime is a Native
    //   wallet then reaches the rail with code, which the rail refuses before anything is signed.
    let executable = match (&a.executable, native) {
        (Some(_), true) => {
            return Err(Error::usage(
                "A Native wallet is an account and runs no wallet code: deploy it without --executable",
            ));
        }
        (Some(path), false) => match read_input(path)? {
            code if code.is_empty() => {
                return Err(Error::usage(format!(
                    "{} is empty: name the reviewed wallet code with --executable",
                    path.display()
                )));
            }
            code => code,
        },
        (None, true) => Vec::new(),
        (None, false) => {
            return Err(Error::usage(
                "A contract wallet deploys reviewed code: name it with --executable",
            ));
        }
    };
    let context = local.context(&a.session.origin);
    // The question of a Native deployment shows the amount as the owner typed it. As for
    // `wallet setup`, a text that is no plain decimal is refused before the question, so the
    // question holds a decimal and nothing that could change how it reads.
    let shown = match (native, a.amount.as_deref()) {
        (true, Some(amount)) => Some(crate::commands::wallet::setup::shown_amount(amount)?),
        _ => a.amount.as_deref(),
    };
    // A Native deployment's rail states what it signs; a rail that states nothing leaves this
    // command's question, which names no effect on the ledger.
    let rail_question = native
        .then(|| {
            allowit_sdk::owner::question(
                context.network,
                allowit_sdk::owner::Question::NativeDeploy { amount: shown },
            )
        })
        .flatten();
    cx.confirm(&rail_question.unwrap_or_else(|| deploy_question(native, context.network, shown)))?;
    let network = cx.rail()?.id;
    let out = shared::deploy(
        &context,
        shared::Deploy {
            draft: &draft,
            agent: &agent.address,
            server: &a.server,
            executable: &executable,
            request_id: &a.session.request_id,
            fee_limit: &a.fee_limit,
            amount: a.amount.as_deref(),
            fee_asset_amount: a.fee_asset_amount.as_deref(),
        },
    )?;
    crate::receipt::show_owner(&mut cx.out, network, out);
    Ok(0)
}
pub(crate) fn fund(a: Fund, cx: &mut Ctx) -> Result<i32> {
    check(cx, &a.session.request_id)?;
    cx.out.request_id = Some(a.session.request_id.clone());
    let local = owner::load(cx, &a.session.owner_key)?;
    let document = read_input(&a.policy_file)?;
    let context = local.context(&a.session.origin);
    // The rail states what its refill signs, such as a transfer or an allowance approval that
    // moves no tokens; a rail that states nothing leaves this command's question.
    let asked = allowit_sdk::owner::question(
        context.network,
        allowit_sdk::owner::Question::Fund { amount: &a.amount },
    )
    .unwrap_or_else(|| {
        "Refill the selected wallet by this amount with one transaction that the owner signs".into()
    });
    cx.confirm(&asked)?;
    let network = cx.rail()?.id;
    let out = shared::fund(
        &context,
        &document,
        &a.session.request_id,
        &a.amount,
        &a.fee_limit,
    )?;
    crate::receipt::show_owner(&mut cx.out, network, out);
    Ok(0)
}
pub(crate) fn activate(a: Activate, cx: &mut Ctx) -> Result<i32> {
    check(cx, &a.session.request_id)?;
    let local = owner::load(cx, &a.session.owner_key)?;
    let document = read_input(&a.policy_file)?;
    let agent = if let Some(name) = a.agent_key {
        let key = cx.key(&name)?;
        key.check_rail(cx.rail()?.id)?;
        Some(key.address)
    } else {
        None
    };
    cx.confirm("Activate this exact policy source and parameters for the selected agent")?;
    let out = shared::activate(
        &local.context(&a.session.origin),
        shared::Activate {
            document: &document,
            agent: agent.as_deref(),
            server: a.server.as_deref(),
            request_id: &a.session.request_id,
        },
    )?;
    cx.out.value(&out);
    Ok(0)
}
pub(crate) fn export(a: Export, cx: &mut Ctx) -> Result<i32> {
    let local = owner::load(cx, &a.owner_key)?;
    let document = read_input(&a.policy_file)?;
    let profile = shared::export(&local.context(&a.origin), &document, &a.activation_id)?;
    cx.out.value(&profile.document()?);
    Ok(0)
}
/// Read original owner receipts without signing or submitting
#[derive(clap::Args, Debug)]
pub(crate) struct Status {
    pub request_id: String,
}
pub(crate) fn status(a: Status, cx: &mut Ctx) -> Result<i32> {
    let out = owner::status(cx, &a.request_id)?;
    let code = status_exit(&out).code();
    let network = cx.rail()?.id;
    crate::receipt::show_owner(&mut cx.out, network, out);
    Ok(code)
}
/// The exit of an owner status: 0 when every transaction is confirmed; 4, as the owner step
/// itself exits, when one failed on the ledger (the step is over: a new request ID starts again);
/// otherwise 5, ask again with the same request ID.
fn status_exit(document: &serde_json::Value) -> crate::exit::Exit {
    use crate::exit::Exit;
    let statuses: Vec<_> = document["transactions"]
        .as_array()
        .map(|items| items.iter().map(|t| &t["status"]).collect())
        .unwrap_or_default();
    if statuses.iter().any(|status| *status == "failed") {
        Exit::Rejected
    } else if !statuses.is_empty() && statuses.iter().all(|status| *status == "confirmed") {
        Exit::Ok
    } else {
        Exit::Uncertain
    }
}
#[cfg(test)]
mod tests {
    use super::{deploy_question, shared::WalletStepAction, status_exit, step_question};
    use crate::exit::Exit;
    use serde_json::json;

    /// TASK-1157: the owner confirms what each step does to the wallet, with the amount of a
    /// stated return.
    #[test]
    fn an_owner_step_names_what_it_does_to_the_wallet() {
        for (action, question) in [
            (
                WalletStepAction::Pause,
                "Pause this wallet with the owner key: the agent can no longer pay",
            ),
            (
                WalletStepAction::Resume,
                "Resume this wallet with the owner key: the agent can pay again",
            ),
            (
                WalletStepAction::Withdraw { amount: None },
                "Return every spendable amount from this wallet to the owner",
            ),
            (
                WalletStepAction::Withdraw {
                    amount: Some("2.5"),
                },
                "Return 2.5 of the wallet's asset from this wallet to the owner",
            ),
            (
                WalletStepAction::Close,
                "Close this wallet account: everything that it holds returns to the owner",
            ),
        ] {
            assert_eq!(step_question(&action), question);
        }
    }

    /// A confirmed step exits 0, a failed one 4 like the step itself, anything else 5.
    #[test]
    fn an_owner_status_exits_by_its_transactions() {
        let of = |statuses: &[&str]| {
            status_exit(&json!({"transactions": statuses
                .iter()
                .map(|s| json!({"status": s}))
                .collect::<Vec<_>>()}))
        };
        assert_eq!(of(&["confirmed"]), Exit::Ok);
        assert_eq!(of(&["confirmed", "confirmed"]), Exit::Ok);
        assert_eq!(of(&["failed"]), Exit::Rejected);
        assert_eq!(of(&["confirmed", "failed"]), Exit::Rejected);
        assert_eq!(of(&["submitted"]), Exit::Uncertain);
        assert_eq!(of(&["submissionUnknown"]), Exit::Uncertain);
        assert_eq!(of(&[]), Exit::Uncertain);
        assert_eq!(status_exit(&json!({})), Exit::Uncertain);
    }

    /// Without a rail's question the owner of a Native deployment confirms the network and the
    /// amount, and this command states no rail's effect; a contract wallet's question does not
    /// change.
    #[test]
    fn a_native_deployment_names_the_network_and_the_amount_and_no_rails_effect() {
        assert_eq!(
            deploy_question(true, "net:test", Some("20")),
            "Set up this agent's wallet on net:test with one transaction that the owner signs, with 20 of the wallet's asset for the agent's payments, and bind this exact policy to it"
        );
        assert_eq!(
            deploy_question(true, "net:test", None),
            "Set up this agent's wallet on net:test with one transaction that the owner signs and bind this exact policy to it"
        );
        for word in ["reserve", "fee float", "fund it", "account"] {
            assert!(!deploy_question(true, "net:test", Some("20")).contains(word));
        }
        assert_eq!(
            deploy_question(false, "net:test", Some("20")),
            "Deploy and fund this exact policy wallet using the owner account"
        );
    }
}
