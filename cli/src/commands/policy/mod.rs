//! Portable source validation, generation, owner workflows and installed-policy inspection.
mod build;
mod check;
mod details;
mod generate;
mod kinds;
mod owner;
mod params;
mod rate;
mod show;
use crate::{ctx::Ctx, error::Result};
pub(crate) use check::EXAMPLES as CHECK_EXAMPLES;
use clap::Subcommand;
pub(crate) use generate::EXAMPLES as GENERATE_EXAMPLES;
pub(crate) const EXAMPLES: &str = "Examples:\n  allowit policy kinds\n  allowit policy check policy.rs\n  allowit policy check policy.rs --compile\n  allowit policy show --source";
/// Generate and validate portable policies or inspect an installed policy
#[derive(Subcommand, Debug)]
pub(crate) enum Command {
    /// Read original owner transaction receipts
    OwnerStatus(owner::Status),
    /// Deploy a reviewed policy: a contract wallet with its executable, or a Native wallet account
    #[command(before_help=owner::EXAMPLES)]
    Deploy(owner::Deploy),
    /// Fund the selected policy wallet
    Fund(owner::Fund),
    /// Approve exact policy source and parameters
    Activate(owner::Activate),
    /// Pause the wallet with the owner key and the RPC alone; needs no Allowit server
    #[command(before_help=owner::STEP_EXAMPLES)]
    Pause(owner::Step),
    /// Resume a paused wallet with the owner key and the RPC alone; needs no Allowit server
    Resume(owner::Step),
    /// Return funds from the wallet to the owner with the owner key and the RPC alone; needs no
    /// Allowit server
    #[command(before_help=owner::STEP_EXAMPLES)]
    Withdraw(owner::Withdraw),
    /// Close a Native wallet account with the owner key and the RPC alone: everything returns
    /// to the owner
    Close(owner::Step),
    /// Verify and cache the active public profile
    Export(owner::Export),
    #[command(subcommand, before_help=params::EXAMPLES)]
    Params(params::Command),
    Revise(params::Revise),
    #[command(before_help=params::UPDATE_EXAMPLES)]
    Update(params::Update),
    #[command(before_help=params::VERIFY_EXAMPLES)]
    Verify(params::Verify),
    ExportPair(params::ExportPair),
    #[command(before_help=build::EXAMPLES)]
    Build(build::Args),
    #[command(before_help=kinds::EXAMPLES)]
    Kinds(kinds::Args),
    #[command(before_help=generate::EXAMPLES)]
    Generate(generate::Args),
    #[command(before_help=show::EXAMPLES)]
    Show(show::Args),
    #[command(before_help=check::EXAMPLES)]
    Check(check::Args),
    #[command(before_help=rate::EXAMPLES)]
    Rate(rate::Args),
}
pub(crate) fn run(command: Command, cx: &mut Ctx) -> Result<i32> {
    match command {
        Command::OwnerStatus(a) => owner::status(a, cx),
        Command::Deploy(a) => owner::deploy(a, cx),
        Command::Fund(a) => owner::fund(a, cx),
        Command::Activate(a) => owner::activate(a, cx),
        Command::Pause(a) => owner::pause(a, cx),
        Command::Resume(a) => owner::resume(a, cx),
        Command::Withdraw(a) => owner::withdraw(a, cx),
        Command::Close(a) => owner::close(a, cx),
        Command::Export(a) => owner::export(a, cx),
        Command::Params(c) => params::run(c, cx),
        Command::Revise(a) => params::revise(a, cx),
        Command::Update(a) => params::update(a, cx),
        Command::Verify(a) => params::verify(a, cx),
        Command::ExportPair(a) => params::export_pair(a, cx),
        Command::Build(a) => build::run(a, cx),
        Command::Kinds(a) => kinds::run(a, cx),
        Command::Generate(a) => generate::run(a, cx),
        Command::Show(a) => show::run(a, cx),
        Command::Check(a) => check::run(a, cx),
        Command::Rate(a) => rate::run(a, cx),
    }
}
pub(crate) fn is_local(command: &Command) -> bool {
    matches!(command, Command::Check(_))
}
fn read(path: &std::path::Path) -> Result<String> {
    String::from_utf8(crate::ctx::read_input(path)?)
        .map_err(|_| crate::error::Error::usage("The policy source must be UTF-8"))
}
