//! `allowit price`: what the selected rail's `price` evidence function observes now, the same
//! observation that a server policy reads with `allowit::price`. For a vault, the vault itself
//! names what one share pays, and the selected wallet's position comes with it. For two assets,
//! the rail's market names what selling an amount pays. The read is free: it needs no key, no
//! server and no credit, and it moves nothing.
use crate::{
    ctx::Ctx,
    error::{Error, Result},
    rails,
};
use allowit_sdk::portable::vendor::price::PriceObservation;
use serde_json::json;

pub(crate) const EXAMPLES: &str = "\
Examples:
  allowit price VAULT
  allowit price VAULT --json
  allowit price VAULT --amount 500000000
  allowit price native USDC --amount 50000000";

/// Read a price now: what one share of a vault pays, with the wallet's shares and their worth,
/// or what selling an amount of one asset for another pays
#[derive(clap::Args, Debug)]
pub(crate) struct Args {
    /// A vault address, or the asset to sell
    pub from: String,
    /// The asset to receive; for a vault it may be omitted and must be the vault's asset
    pub to: Option<String>,
    /// INTEGER base units of FROM: shares of the vault, or the amount to sell [default for a
    /// vault: one share]
    #[arg(long, value_name = "UNITS")]
    pub amount: Option<String>,
    /// The account whose vault shares to value [default: the selected wallet]
    #[arg(long, value_name = "ADDR")]
    pub holder: Option<String>,
}

/// The `price` evidence function of every rail.
const FUNCTION: &str = "price";

pub(crate) fn run(a: Args, cx: &mut Ctx) -> Result<i32> {
    if let Some(amount) = &a.amount
        && (amount.is_empty()
            || amount.starts_with('0')
            || !amount.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(Error::usage(
            "--amount takes INTEGER base units, such as 10000000",
        ));
    }
    let rail = cx.rail()?;
    let holder = match a.holder {
        Some(holder) => {
            rails::address::check_wallet(rail.family, &holder)?;
            Some(holder)
        }
        None => cx.wallet(rail)?,
    };
    let mut args = json!({"network": rail.id, "from": a.from});
    if let Some(to) = &a.to {
        args["to"] = to.as_str().into();
    }
    if let Some(amount) = &a.amount {
        args["amount"] = amount.as_str().into();
    }
    if let Some(holder) = &holder {
        args["holder"] = holder.as_str().into();
    }
    let mut facts = json!({"network": rail.id});
    if let Some(rpc) = cx.rpc_url(rail)? {
        facts["rpc"] = rpc.into();
    }
    let plugin = allowit_sdk::plugins::for_network(rail.id)?;
    let seen = allowit_sdk::plugins::invoke_policy_function(plugin.id(), FUNCTION, &args, &facts)?;
    // Every rail answers Core's common form; an answer in another form is the rail's error.
    // `--json` prints the answer as the rail gave it, also one in another form, and then fails.
    let observation = PriceObservation::from_value(&seen);
    if cx.out.json {
        cx.out.json_value(&seen);
    } else if let Ok(observation) = &observation {
        cx.out.table(&rows(&a.from, a.to.as_deref(), observation));
    }
    observation?;
    Ok(0)
}

/// When the observation was made, as UTC time: the close time of the ledger it read.
fn when(observed_at: u64) -> String {
    let Ok(secs) = i64::try_from(observed_at) else {
        return "unknown".into();
    };
    // Days since 1970-01-01 to a civil date (H. Hinnant, `civil_from_days`).
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// The text rows of an observation in Core's common form. A price is scaled by 10^7; every
/// amount of a vault reads with the precision that the observation states.
fn rows(from: &str, to: Option<&str>, seen: &PriceObservation) -> Vec<Vec<String>> {
    let row = |k: &str, v: String| vec![k.to_owned(), v];
    let price = seen.price_text();
    let seen_at = row(
        "seen",
        format!("{} ({})", when(seen.observed_at), seen.source),
    );
    let Some(vault) = &seen.vault else {
        let to = to.unwrap_or("?");
        let mut out = vec![
            row("price", format!("1 {from} = {price} {to}")),
            row("depth", format!("{} base units of {from}", seen.depth)),
        ];
        if seen.trades > 0 {
            out.push(row(
                "trades",
                format!(
                    "{} {to} on average over {} recent trades",
                    seen.trade_average_text(),
                    seen.trades
                ),
            ));
        }
        out.push(seen_at);
        return out;
    };
    let symbol = vault.asset_code.as_deref().unwrap_or(&vault.asset);
    let mut out = vec![
        row("vault", from.to_owned()),
        row("price", format!("1 share = {price} {symbol}")),
    ];
    if Some(vault.shares) != 10i128.checked_pow(u32::from(vault.share_decimals)) {
        out.push(row(
            "redeem",
            format!(
                "{} shares pay {} {symbol}",
                vault.share_text(vault.shares),
                vault.asset_text(vault.paid)
            ),
        ));
    }
    if let (Some(held), Some(worth)) = (vault.held, vault.held_value) {
        out.push(row(
            "position",
            format!(
                "{} shares, worth {} {symbol}",
                vault.share_text(held),
                vault.asset_text(worth)
            ),
        ));
    }
    if let Some(reserves) = vault.reserves {
        out.push(row(
            "reserves",
            format!("{} {symbol}", vault.asset_text(reserves)),
        ));
    }
    if !vault.executable {
        // The quote is of one share unless `--amount` names another figure, so the answer
        // names the figure: a wallet that holds less can still redeem what it holds.
        let mut answer = format!(
            "no for {} shares: the vault cannot redeem that many now",
            vault.share_text(vault.shares)
        );
        if let Some(held) = vault.held.filter(|held| (1..vault.shares).contains(held)) {
            answer.push_str(&format!("; --amount {held} asks about the position"));
        }
        out.push(row("redeemable", answer));
    }
    out.push(seen_at);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn text(from: &str, to: Option<&str>, seen: Value) -> Vec<String> {
        rows(from, to, &PriceObservation::from_value(&seen).unwrap())
            .into_iter()
            .map(|r| r.join(" "))
            .collect()
    }

    #[test]
    fn a_vault_observation_reads_as_its_share_price_and_the_position() {
        let seen = json!({
            "price": "9400000", "depth": "0", "tradeAverage": "0", "trades": 0,
            "observedAt": 1_795_003_303u64, "source": "CVAULT preview_redeem at ledger 5795931",
            "vault": {"asset": "CASSET", "assetCode": "COIN", "assetDecimals": 7,
                "shareDecimals": 7, "shares": "10000000", "paid": "9400000",
                "executable": true, "ledger": 5_795_931,
                "held": "1000000000", "heldValue": "940000000"}
        });
        assert_eq!(
            text("CVAULT", None, seen),
            [
                "vault CVAULT",
                "price 1 share = 0.94 COIN",
                "position 100 shares, worth 94 COIN",
                "seen 2026-11-18T12:01:43Z (CVAULT preview_redeem at ledger 5795931)",
            ]
        );
    }

    /// A test vault whose asset has six decimals: its amounts read with the precision that the
    /// observation states, not with seven.
    #[test]
    fn a_vaults_amounts_read_with_the_precision_that_it_states() {
        let seen = json!({
            "price": "10000000", "depth": "0", "tradeAverage": "0", "trades": 0,
            "observedAt": 0, "source": "state, program P",
            "vault": {"asset": "MINT", "assetCode": "USDC", "assetDecimals": 6,
                "shareDecimals": 6, "shares": "2500000", "paid": "2500000",
                "executable": false, "ledger": 120, "code": "P", "reserves": "2000000",
                "shareSupply": "2000000", "held": "2000000", "heldValue": "2000000"}
        });
        assert_eq!(
            text("STATE", None, seen),
            [
                "vault STATE",
                "price 1 share = 1 USDC",
                "redeem 2.5 shares pay 2.5 USDC",
                "position 2 shares, worth 2 USDC",
                "reserves 2 USDC",
                "redeemable no for 2.5 shares: the vault cannot redeem that many now; --amount 2000000 asks about the position",
                "seen 1970-01-01T00:00:00Z (state, program P)",
            ]
        );
    }

    /// A wallet that holds nothing, or as much as the quote, gets no other amount to ask about.
    #[test]
    fn a_refused_quote_names_its_amount_and_only_a_smaller_position() {
        for (held, answer) in [
            (
                "100000",
                "redeemable no for 1 shares: the vault cannot redeem that many now; --amount 100000 asks about the position",
            ),
            (
                "0",
                "redeemable no for 1 shares: the vault cannot redeem that many now",
            ),
            (
                "1000000",
                "redeemable no for 1 shares: the vault cannot redeem that many now",
            ),
        ] {
            let seen = json!({
                "price": "10000000", "depth": "0", "tradeAverage": "0", "trades": 0,
                "observedAt": 0, "source": "state, program P",
                "vault": {"asset": "MINT", "assetCode": "USDC", "assetDecimals": 6,
                    "shareDecimals": 6, "shares": "1000000", "paid": "1000000",
                    "executable": false, "ledger": 120, "code": "P", "reserves": "110000",
                    "shareSupply": "110000", "held": held, "heldValue": held}
            });
            assert!(
                text("STATE", None, seen).contains(&answer.to_owned()),
                "{held}"
            );
        }
    }

    #[test]
    fn an_amount_of_shares_and_a_market_pair_read_as_what_they_pay() {
        let vault = json!({
            "price": "9600000", "depth": "50000000", "tradeAverage": "0", "trades": 0,
            "observedAt": 0, "source": "s",
            "vault": {"asset": "CASSET", "assetCode": null, "assetDecimals": 7,
                "shareDecimals": 7, "shares": "50000000", "paid": "48000000",
                "executable": true, "ledger": 1, "code": "CODE"}
        });
        let shown = text("CVAULT", None, vault);
        assert_eq!(shown[1], "price 1 share = 0.96 CASSET");
        assert_eq!(shown[2], "redeem 5 shares pay 4.8 CASSET");
        let market = json!({"price": "1234567", "depth": "50000000", "tradeAverage": "1200000",
            "trades": 3, "observedAt": 0, "source": "market.example ledger 1"});
        let shown = text("native", Some("USDC"), market);
        assert_eq!(shown[0], "price 1 native = 0.1234567 USDC");
        assert_eq!(shown[2], "trades 0.12 USDC on average over 3 recent trades");
        assert_eq!(
            shown[3],
            "seen 1970-01-01T00:00:00Z (market.example ledger 1)"
        );
        assert_eq!(when(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(when(u64::MAX), "unknown");
    }

    /// A rail's own form, such as one without the precision of the vault's asset, is refused.
    #[test]
    fn an_answer_in_another_form_is_refused() {
        let own = json!({"price": "9600000", "observedAt": 0, "source": "s",
            "vault": {"asset": "CASSET", "shareDecimals": 7, "shares": "1", "paid": "1"}});
        assert!(PriceObservation::from_value(&own).is_err());
    }
}
