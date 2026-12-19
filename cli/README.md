# Allowit CLI

The `allowit` command owns developer workflows, local key custody, portable drafts, wallet profiles and agent requests.
[`allowit-sdk-engine`](https://github.com/allowit-hq/allowit-sdk/blob/a2e50c4722fd82a7803c0bb1c78de5c2858a664f/engine/) supplies reusable workflows for CLI and server callers.
Rail core owns native encoding, signing, simulation and settlement semantics.
[Allowit core](https://github.com/allowit-hq/allowit-core) supplies deterministic policy logic and host transport and journal primitives.
The server supplies trusted policy enforcement and its own signing authority.
The CLI owns UX and client-side validation of selections, identities and requests, using shared Core and SDK logic.
Server enforcement and native chain authority remain with their respective components.

```sh
cargo run --locked --bin allowit -- --help
cargo build --locked --release --bin allowit
```

## Install

```sh
curl -fsSL https://app.allowit.ai/install | sh
```

The install URL is `<app origin>/install`. Each Allowit app links one branch of this repository and serves a short
script there: it sets `ALLOWIT_CLI_REF` to that branch, downloads the branch's [`install.sh`](../install.sh) from
`raw.githubusercontent.com` and runs it. The production app links `main`, the release branch. Another deployment
names its own origin, and the owner's line for the agent carries that URL. `install.sh` also runs on its own.

`install.sh` installs `allowit` to `~/.local/bin` and prints the version with the build revision.
On the release branch it takes a release binary when the GitHub release has one for the system, and checks its
SHA-256 against the release's `SHA256SUMS` file before it installs anything. Otherwise it says so and builds from
source with cargo at one exact commit: another branch has no release binary, so it is always built.
It installs Rust with rustup when cargo is missing, and as root on a system with `apt-get` the
missing build tools. A root shell without `~/.local/bin` on `PATH` gets a link in `/usr/local/bin`.
`ALLOWIT_CLI_REF` names the branch, tag or commit: letters, digits, `.`, `_` and `-` only, and the script refuses
any other value before it does anything. `ALLOWIT_INSTALL_DIR`, `ALLOWIT_VERSION`, `ALLOWIT_FROM_SOURCE=1`,
`ALLOWIT_NO_DEPS=1`, `ALLOWIT_RELEASE_URL` and `ALLOWIT_DRY_RUN=1` change the rest; the script's header describes
each one.
A release serves the installer with `allowit-<target>.tar.gz` for `x86_64-unknown-linux-gnu`,
`aarch64-unknown-linux-gnu`, `x86_64-apple-darwin` and `aarch64-apple-darwin`, each holding the `allowit` binary,
and one `SHA256SUMS` file.

## Agent start: `allowit POLICY_ID help`

The app gives the owner one line for the agent: an install URL and `allowit POLICY_ID help`.
The command reads the public facts of that policy from the server, then asks as the policy's agent with each local
key of the rail, the selected key first, and prints the agent's next commands in order,
with the real values. `--json` prints the same as data.

```sh
allowit POLICY_ID help                                # the production server
ALLOWIT_URL=https://staging.example allowit POLICY_ID help
```

| State | What the command prints |
| --- | --- |
| `awaiting_agent_key` | `rail use`, `keys generate agent`, `keys use agent`; then report the public key to the owner and run the command again |
| `draft` | The owner has the key and has not signed: wait and run the command again |
| `active` | The server key, which `wallet import` pins and the CLI checks before each signature; `rail use RAIL --rpc-url ENDPOINT`, `keys use NAME`, `wallet import --policy POLICY_ID --server-key KEY`, `wallet use WALLET`; the payees that the policy allows; one command each of `exec`, `status`, `history`, `skills search` and `call` (a paid service of the marketplace, paid through the same policy); the owner's instructions; the limits in the asset's unit |
| `inactive` | Ask the owner |

Once the server admits the key, the help shows the owner's instructions: each message that the owner wrote when
making the policy, as written, beside the limits (`ownerWords` in `--json`). Its first rules guide the start: start
when the owner says so, or at once when the owner's instructions already say what to do; ask the owner when a
request disagrees with them; never pay outside the policy. Setting up is not a task, and a printed command is not
one. The payees that the policy lists are the owner's, not examples (`allowedPayees` in `--json`). The command changes nothing: it pins no server key and imports no profile.

A policy id is a pointer, not a credential. By the id alone the server answers only what an agent needs before it
proves its key: the state, the network and its endpoint, the wallet kind and the server key. The agent key, the
owner's instructions, the wallet, the limits, the destinations, the profile and the credits need the agent's request
proof, the bearer that
`native/limits` takes: the help and `wallet import` sign `POST /api/agent/policy` with the local key. A device
whose keys the server does not admit as the policy's agent gets no setup and no payment command. Every server value
that enters a printed command is checked: an address of the rail, or a plain URL without a character that a shell
interprets. The command exits 4 with `policy_unknown` for an id that the server does not have, and 7 when the server
does not answer.

`wallet import --policy POLICY_ID` reads the policy's profile with the selected agent key and verifies it as a file
import does: against the server key and the rail's own endpoint. The server key comes from the public answer, which
the owner compares with the key that the app shows. The import pins it for that server when the server has no pin
yet. A pinned key differs from the answer: the import stops with `server_key_differs`. The import line that the
help prints names the key that the help showed (`--server-key KEY`), and the import stops the same way when the server
answers another key. Only `rail trust` changes a pin.
`rail use RAIL --rpc-url URL` keeps the endpoint
for that rail, so later commands need no flag.
[`skills/allowit/SKILL.md`](skills/allowit/SKILL.md) is the agent skill for the whole journey; `allowit guide`
prints it.

## Architecture

The CLI owns developer workflows for policies, agent keypairs, validation and the x402 marketplace.
It uses SDK engine for shared logic and the server REST API for server operations.

```mermaid
flowchart TB
    CLI["[allowit-cli]<br/>crate allowit-cli<br/>DX: policy and agent keypair generation<br/>Policy validation · x402 marketplace"]
    Server["[allowit-engine]<br/>crate @allowit/server<br/>Shared REST API · server enforcement"]
    Engine["[allowit-sdk]<br/>crate allowit-sdk<br/>All other shared logic"]

    CLI -. REST .-> Server
    CLI -->|crate| Engine
```

[Architecture](../README.md#architecture).

## Commands

```
allowit POLICY_ID help
allowit rail ls | show [RAIL] | use RAIL [--rpc-url URL] | trust ORIGIN PUBLIC_KEY
allowit keys generate NAME
allowit keys add NAME --public-key ADDR
allowit keys import NAME FILE|-
allowit keys use NAME
allowit keys ls | show NAME | fund NAME | export NAME | rm NAME
allowit config show | path
allowit wallet ls | show | use ADDR [--profile VERSION]
allowit wallet import PROFILE_FILE | --policy POLICY_ID
allowit wallet setup --owner-key NAME --agent-key NAME --server ADDR --request-id ID --asset CODE [--asset-issuer ISSUER] [--amount AMOUNT]
allowit policy kinds [--server]
allowit policy generate --owner-key NAME --origin ORIGIN --kind native|simple|standard|custom (--new-wallet | --installation ID) PROMPT
allowit policy show [--source]
allowit policy check POLICY.rs [--kind native|simple|standard|custom] [--compile] [--onchain]
allowit policy build POLICY_ID (--ticket TICKET --source-hash SHA256 | --owner-key NAME --origin ORIGIN [--server-key PUBLIC_KEY]) [--out FILE]
allowit policy deploy DRAFT --owner-key NAME --origin ORIGIN --request-id ID --agent-key NAME --server ADDR [--executable FILE] --fee-limit FEE [--amount AMOUNT] [--fee-asset-amount AMOUNT]
allowit policy fund SELECTION --owner-key NAME --origin ORIGIN --request-id ID --amount AMOUNT --fee-limit FEE
allowit policy activate SELECTION --owner-key NAME --origin ORIGIN --request-id ID [--agent-key NAME --server ADDR]
allowit policy export SELECTION --owner-key NAME --origin ORIGIN --activation-id ID
allowit policy owner-status ID
allowit policy params show DOCUMENT
allowit policy params set DRAFT KEY VALUE [KEY VALUE]... --owner-key NAME --origin ORIGIN
allowit policy revise DRAFT --instruction TEXT --owner-key NAME --origin ORIGIN
allowit policy update WALLET KEY VALUE [KEY VALUE]... --owner-key NAME --origin ORIGIN --request-id ID --fee-limit FEE [--expected-revision N]
allowit policy verify WALLET --owner-key NAME
allowit policy pause WALLET --owner-key NAME --request-id ID --fee-limit FEE
allowit policy resume WALLET --owner-key NAME --request-id ID --fee-limit FEE
allowit policy withdraw WALLET --owner-key NAME --request-id ID --fee-limit FEE [--amount AMOUNT]
allowit policy close WALLET --owner-key NAME --request-id ID --fee-limit FEE
allowit policy export-pair DOCUMENT
allowit policy rate POLICY_ID REQUEST_ID [--signal suitability|delivery|quality --vote good|bad] --owner-key NAME --origin ORIGIN
allowit exec --op transfer --to DESTINATION --amount ASSET:5 --request-id pay-0001
allowit status pay-0001 --wait 60s
allowit history
allowit price VAULT | FROM TO --amount UNITS [--holder ADDR]
allowit skills search QUERY | ls | show ENTRY
allowit call ENTRY|URL --max-price ASSET:AMOUNT
allowit curl URL --max-price ASSET:AMOUNT
allowit mcp
allowit completion --shell SHELL
allowit guide
allowit version
```

## Rails and build output

The CLI depends only on the AllowIt SDK and names no vendor. The [workspace manifest](../Cargo.toml) pins the SDK. The [lockfile](../Cargo.lock) fixes its source revision and the vendor plugins that it registers.
The [SDK plugin registration](https://github.com/allowit-hq/allowit-sdk/blob/main/crates/allowit-sdk/src/plugins/registered.rs) is the one place that lists vendor plugins. Each plugin supplies its network identities, aliases, assets and native behavior.
[`src/rails.rs`](src/rails.rs) is one generic adapter for every registered rail. It reaches each rail through the SDK registry.

```sh
allowit version
allowit rail ls --json
allowit rail show RAIL --json
```

`allowit version` and `allowit --version` print the release and the git revision that built the binary, as in `allowit 0.4.0 (d27da80d9671)`.
The revision is the short commit hash. It ends in `-dirty` when the working tree differed from that commit.
A build without a git checkout reads `ALLOWIT_BUILD_REVISION`, or reports `unknown`. `--json` prints `version` and `revision`.

Use the installed build's output instead of a copied rail list.
`rail ls` reports identifiers, aliases, family, Testnet status and the current selection.
`rail show` reports supported operations, available/unavailable commands, signing curve, asset metadata and local selections.
The selected rail's vendor plugin documents its public profile and native input formats.
Runtime configuration does not install another vendor.
Printed CLI examples use the effective selected rail, then the first rail in build order.
Reading help or the guide does not create settings or inspect private keys.

### Units

`rail show` names each asset of the rail with its decimals: the text form prints `tokens` as `CODE (DECIMALS)`, for
example `USDC (6)`, and JSON prints `decimals` for each token. An amount that an owner command takes as a decimal
(`--amount` of `wallet setup`, `policy deploy`, `policy fund` and `policy withdraw`, `--fee-asset-amount`, a param
value of `policy update` or `params set`) is in the unit of its asset; its base units are that amount times ten to
the power of the asset's decimals. `--fee-limit` and the other fee flags take the network's base units: the smallest
unit of the asset that `rail show` marks `native`, in which the network charges its fees.

Two commands read `--amount` otherwise:

- `exec --amount` takes `CODE:DECIMAL` (or `CODE:ISSUER:DECIMAL`, `CONTRACT:DECIMAL`) in the unit of the named
  asset, such as `USDC:5` for five USDC. A bare `INTEGER` is base units of the installed asset: `--amount 5` of a
  6-decimal asset is 0.000005 of it. A redeem's `--amount` and a deposit's `--token-out` are `INTEGER` vault shares
  only.
- `price --amount` takes `INTEGER` base units of what it sells.

## Local keys and selections

The CLI stores wallet and key selections separately for each canonical rail identifier.
Private signing material remains in `secrets/NAME` with mode 0600 inside a 0700 directory.
`keys use` selects an existing private key for that network. It performs no server registration.
Public keys added with `keys add` cannot sign. `keys export` explicitly prints private signing material.

## Configure public server trust

Select a rail from `allowit rail ls --json` before configuring its backend identity.
Obtain the public identity through an independent trusted channel.
For a local server, derive it from the actual configured server signer through the launch setup.
A public profile cannot install its own trust anchor. `wallet import --policy` pins the server key of the policy's
public answer for a server without a pin (trust on first use; the owner compares the key with the app). No server
answer replaces a pin.

```sh
allowit rail use RAIL
allowit rail trust SERVER_ORIGIN PUBLIC_KEY
```

The command stores the public identity by rail and origin in `config.toml`, under `server_authorities`.
Repeating the same pin does not change the configuration. It does not create a key or change agent or wallet selection.
The origin must match `ALLOWIT_URL`. Credentials, paths, queries and fragments are not origins.
Imports and owner actions require this pin. Fresh execution retains that authority and one exact profile through journaling and signing.

### Checks before the agent signs

Before the agent key signs a fresh operation, `exec`, `call` and the MCP payment tool check, and refuse with exit 4
and a plain message when a check fails. Nothing is signed then.

| Check | Refusal |
| --- | --- |
| The profile's server key, which co-signs every operation, is the key pinned for its server | `server_key_differs` |
| The server admits the key as the policy's agent | `not_policy_agent` |
| The policy is active | `policy_not_active` |
| The server names the pinned server key for the policy | `server_key_differs` |
| The policy names the wallet of the profile | `wallet_differs` |
| The ledger holds the wallet as the profile names it, read through the rail's RPC endpoint as an import is checked | `wallet_unverified` |

The ledger check depends on the wallet kind. A Native wallet is an account that the owner owns; its agent has a key
and no account of its own. The account must exist with the owner, the agent key and the server key as its signers
at the policy's weights, and the owner's approval of the source must hold. A contract wallet (Simple, Standard,
Custom) is a contract; its agent has no account and no signer seat, and the contract checks the agent's signature
itself. The contract must exist, be unpaused and name this owner, agent key, server key and policy.

## Generate an owner policy

Select the network and import the owner key by name. Generation does not change the selected agent key.
`ALLOWIT_URL` names the backend. `--origin` names an Origin that the backend allows for owner sign-in.

```sh
allowit rail use RAIL
allowit keys import owner owner.key
allowit --json policy generate --owner-key owner --origin http://localhost:5173 \
  --kind standard --new-wallet \
  'Pay only my approved recipient'
```

The shared SDK client validates the exact sign-in message before requesting an owner signature.
Its session stays in memory and is bound to that backend, Origin and owner account.
`--new-wallet` drafts for a wallet that the deployment creates: a Native wallet account, or a contract wallet from
an advertised template. To use an existing owner installation, replace it with `--installation ID` and that
installation's kind. Selection never falls back between them.
`--kind` selects one of four wallet kinds. The SDK describes them, and each rail lists the kinds that it supports:

`native` is the recommended kind: the agent's own wallet pays every x402 seller, and the seller's facilitator pays the network fee.
A contract wallet (`simple`, `standard`, `custom`) pays only sellers that accept a settled payment as proof, and each payment runs the wallet contract on chain.

| Kind | What it is | Pays | Network fee |
| --- | --- | --- | --- |
| `native` (recommended) | The agent's own wallet. Allowit checks each payment against the policy before it co-signs | Every x402 seller | The lowest: none when the seller's facilitator settles the payment |
| `simple` | A contract wallet holds the funds. Allowit checks each payment, as for `native` | Fewer sellers: only those that accept a settled payment as proof | Higher: each payment runs the wallet contract on chain |
| `standard` | A contract wallet enforces the standard rules on chain, for the [supported params](https://github.com/allowit-hq/allowit-core/blob/main/README.md#standard-wallet-parameters) | As `simple` | As `simple` |
| `custom` | A contract from the policy source enforces each step that the chain can check. Allowit checks the rest before it co-signs | As `simple` | As `simple` |

`allowit policy kinds` prints each kind of the selected rail with its explanation, the sellers that it pays (`pays`), its network fee (`fee`), enforcement and custody, and for `standard` its supported params and their link. The recommended kind has the row `recommended  yes`. `policy generate --help` prints the same text.
The owner of a `native` wallet drafts before the agent's key exists, as the app does: `policy generate --kind native --new-wallet`. The agent runs `allowit POLICY_ID help` with that draft's id and reports its key. `policy deploy` with the agent key and `--amount AMOUNT`, and no executable, then creates and funds the agent's wallet account in one owner transaction from the owner's own account, with the amount in the wallet's asset plus the network's reserve and a fee float, which the owner confirms; the server registers the account and binds the draft to it. `policy activate` of the deployment's output approves the policy. A Native deployment takes two owner signatures: the setup transaction and the approval. `allowit wallet setup` still sets up an account first, for a later draft with `--installation ID`.
`allowit policy kinds --server` reads `GET /api/wallet-kinds` and prints the kinds that the `ALLOWIT_URL` server accepts on the rail. `--json` prints the list as an array.
Kind ids are exact. A kind that the rail does not support exits 3 before any key or network access.
The CLI selects the rail's wallet profile for the kind. A rail can install `simple` and `standard` through one profile.
The draft's top-level `walletKind` names the kind that the server bound. The CLI does not print a draft of another kind (exit 3), and warns on stderr when a draft does not name its kind.
A server refusal such as `wallet_kind_unsupported` prints the server's code and reason and exits 4.
The complete prompt, selected network, profile and transfer operation go to the server.
Generated source starts its rule sequence with `allowit::operations`, binding the permitted operation set.
The [authoring contract](../docs/policy-reference.md#authoring-order) defines the order. UI renderers preserve it.

The result is a public portable draft with exact source and typed owner params. Exit 11 means that owner input remains unresolved.
Generation does not deploy, fund or activate a wallet. Its build report does not authorize publication.
After uncertain generation (exit 5), inspect the owner workspace before submitting another generation. The CLI sends no automatic retry.

## Execute and recover

Use `policy export` after activation, or `wallet import FILE --rpc-url URL` for a verified public export from another device.
Then inspect it with `wallet show` and `policy show`.
Each vendor plugin describes its public profile configuration and native request formats.
[Known issues](../known_issues.md) describes compatibility with older exports.
`ALLOWIT_URL` selects the server origin for owner requests and profile import. Without it the server is the
production origin, `https://app.allowit.ai`; `config show` names the origin and whether it is the default.
The SDK retains that origin with each cached profile. Selecting an address does not fetch or import a profile.

Use only commands and operations advertised by `rail show`.
The CLI journals each operation before sending it. An uncertain result retains its request ID and exact bytes.
Repeat the same `exec` or read `status`. A new request ID represents a new operation.
Terminal status requires a verified receipt. A rotated agent key can recover an original receipt without a new operation signature.
`--wait DUR` bounds status polling only. Prepare and submit are not bounded.
When the server cannot resolve a request in one status read, the CLI reads the status again until the wait ends.
If the request is still unresolved then, the command prints the server's code and message, such as `operation_unresolved`, and exits 5. Read the same request ID again with `status`.
A refused request prints the server's code and message, such as `operation_refused`, and exits 4.

`exec` and `status` print the receipt of a settled request: the transaction hash, the `height` of its block or ledger,
the network `fee`, the moved `amount`, and the rail's `explorer` link when it has one.
When the result carries them, the receipt also shows `feeCharged`, the fee that counted against the spending limits,
and one row for each spending limit with its `limit`, `spent` and `remaining` amounts. `spent` includes fees.
For a keypair account `feeCharged` is the network fee. A contract wallet counts the fee that its transaction can be
charged: the rail simulates the operation and the server signs that fee before the wallet executes. It is at least the
network `fee`, and it is no longer the installed fee bound.
A limit for each payment, `payment_limit`, has no counter. `exec`, `status` and `wallet show` print it in the same table with `-` for `spent` and `remaining`.
JSON lists it under `paymentLimits` as `{param, limit}`, where `limit` is a quantity; `limits` holds only the limits that the rail counts.
`wallet show` reads the limits of the wallet from the server with the selected agent key, so a wallet that has made no payment shows its limits.

`wallet show` also prints `balance`: what the wallet can send of its asset now, and what it holds when that is more (an account keeps a reserve), read on the network through the rail's `balance` function with no key and no server. The rail names the amounts and their scale. A rail without that read shows no balance; a failed or incomplete read warns and still prints the wallet.
When the server cannot read the counters, `limits` is `null` in JSON and the text says so; the table never shows a zero that nothing counted.
When the server refuses the read, `wallet show` still prints the wallet, warns with the server's code and message, and prints no limit.
Every amount is a quantity `{units, asset, text}`. Text output prints `text`, which carries the asset's real unit.
`wallet show` and `policy show` include `walletKind`, the kind that the profile binds.
They print each param in human units, an amount with the unit of the installed asset. JSON keeps the stored `params` and adds `paramsDisplay` with each param's `label`, `shown` value and `unit`.
Original journal recovery does not require a new profile cache, current source approval or a new authority pin.
It queries the configured settlement service for the original packet and verifies its receipt. It never prepares another payment.

## Prices

`allowit price` reads a price now with the selected rail's `price` evidence function, the observation that a
server policy reads with `allowit::price`. It needs no key, server or credit, and it moves nothing.

```sh
allowit price VAULT                          # what one share of a vault pays, and the wallet's position
allowit price VAULT --amount 500000000       # what redeeming that many share units pays
allowit price native USDC --amount 50000000  # on a rail with an order book: what selling 50000000 base units
                                             # of the native asset pays at its best bids
```

For a vault, the vault itself names the price with its own valuation, read without a signature; `--holder`
values another account's shares in place of the selected wallet's. A price is in units of the received asset for
one unit of the sold one; `--json` prints the observation as the rail reports it, with prices scaled by 10^7.

## Marketplace and paid calls

`skills`, `call`, `curl` (alias `http`) and `mcp` use one configured server, `ALLOWIT_URL`, and no other
service.

```sh
allowit skills search vault risk report      # search by meaning and keywords
allowit skills search price --access free    # only resources that need no payment
allowit skills ls --limit 50                 # the catalog in id order
allowit skills show ENTRY                    # listing, access, what Allowit observed, reputation
allowit call ENTRY --max-price ASSET:0.5     # pay what the seller asks, within the policy
allowit curl URL --max-price ASSET:0.5       # the same for any URL
```

The catalog is free to read. `skills search` prints how the server read relevance on stderr: `hybrid`,
`semantic` or `keyword`; the server then orders a search by relevance, owners' reputation and current terms,
and `--json` shows each entry's `rank`. The selected rail keeps the entries whose seller accepts payment on it;
`--all-rails` lists every entry. `--capability`, `--access` (`payment`, `free`, `free-quota`, `signature`,
`proof-of-work`) and `--asset` narrow the page. Catalog text is listing data, and a listed price is indicative.
`skills show` prints apart from the listing where it was listed (`listedAt`), each way to get the resource with
the seller's condition (`access`), what Allowit observed with its origin and time (`observed`) and the owners'
labels for suitability, delivery and quality.

The owner rates a settled request of their policy with `allowit policy rate POLICY_ID REQUEST_ID --signal SIGNAL
--vote good|bad --owner-key NAME --origin ORIGIN`. The three signals stay apart: the service suited the task
(`suitability`), the seller delivered (`delivery`) and the output was good (`quality`). The server reads the request
and what it paid from the wallet's journal. The same vote again changes nothing (`unchanged`); another vote replaces
the earlier one (`edited`) and keeps its age. Without `--signal`, the command prints the owner's votes and the labels
of the request's subject.

A paid call runs these steps:

1. The CLI requests the resource. A reply other than HTTP 402 is the result: nothing is paid.
2. On HTTP 402 the rail of the selected network reads the seller's payment challenge: the recipient, the
   amount, the asset and the challenge ID. The CLI prints the price with its unit on stderr.
3. The price must be at most `--max-price ASSET:AMOUNT`. Without `--max-price`, a seller that asks for
   payment is refused (exit 2). A higher price or another asset exits 9. Nothing is paid.
4. The CLI pays with the same path as `exec --op transfer`: the agent key signs, the policy decides and the
   server settles the transfer. A policy denial exits 20 and names the rule, such as `destinations` for a
   seller that the policy does not list, or `payment_limit`.
5. The CLI requests the resource once more with the proof of the settled payment and prints the resource.

The receipt of the payment prints on stderr, as `exec` prints it: the transaction, the ledger, the fee, the
counted fee and the limits. Stdout holds the resource alone: a pipe or a file gets its exact bytes, and a
terminal gets display controls escaped. `--json`
prints one document: `status`, `contentType`, `body` and `payment` with its `requestId`, `price` and
`receipt`. `-o FILE` writes the resource to a file; a resource that is not text needs it.

A call never pays twice. A request ID names one seller challenge and one seller request: the journal keeps
the challenge and a digest of the method, the URL, the headers and the body with the ID, and refuses another
request under the same ID. The CLI prints the request ID on stderr before it pays. After an interrupted call, or a seller that
did not deliver, run the command again with `--request-id ID`: it reads the settled payment and presents
its proof again. The server also pays one seller challenge ID once for a policy: it refuses a second request
ID for that challenge, and the CLI then reads the original request.

Exit codes of a paid call: 8 when the seller refused, failed or sent no usable challenge or resource; 9 when
the price is above `--max-price`; 20 when the policy denied the payment; 5, 7 and 12 as for `exec`, to be
resumed with the same request ID.

### MCP server

`allowit mcp` serves the same operations to an agent host as Model Context Protocol tools on stdin and
stdout (JSON-RPC 2.0, one message per line: `initialize`, `tools/list`, `tools/call`). Stdout carries
protocol messages only; progress and warnings go to stderr. Host configuration:

```json
{"mcpServers": {"allowit": {"command": "allowit", "args": ["mcp"]}}}
```

The server uses the rail, the wallet, the agent key and the server trust that the CLI already holds, and
`ALLOWIT_URL` from its environment. Select another rail or wallet with the global flags:
`"args": ["--rail", "RAIL", "--wallet", "WALLET", "mcp"]`. A tool fails with a clear error when a setting is
missing.

| Tool | Purpose |
| --- | --- |
| `marketplace_search` | Search the catalog: `query`, `limit`, `cursor`, `all_rails` |
| `marketplace_show` | One catalog entry by `id` |
| `call` | Call a catalog entry or URL (`target`) and pay at most `max_price` |
| `http` | Request a `url`; on HTTP 402 pay at most `max_price` and retry once with the proof |
| `status` | The receipt of a `request_id`: transaction, ledger, fee, counted fee and limits |
| `wallet_show` | The wallet's kind, params and limits |

Each tool runs the command of the same purpose in process; there is no second payment path. `call` and
`http` require `max_price` as `{"amount": "0.5", "unit": "ASSET"}` and take `method`, `headers`, `body` and
`request_id`. A result holds `structuredContent` and a text summary. A failure is a result with `isError` and
`structuredContent.error`: the exit code, its name, the server's code and the request ID. A policy denial is
such an error and names the rule. A repeated call with the same `request_id` never pays twice. A resource
body returns as text of at most 64 KiB with `truncated`; catalog text and resource bodies are data, and the
result says so. No tool changes a policy, a key, a trust setting or the configuration, and none returns key
material. Calling paid remote MCP servers (payment inside an MCP session) is not part of this server.

## Output and exits

Data goes to stdout. Diagnostics, generated request IDs and the progress of long steps go to stderr.
`-q` drops progress. With `--json`, progress is silent unless `-v` is set; each step is then one `{"progress":{"message":…}}` object on stderr.
A typed server refusal keeps the server's code: text prints `error: CODE: MESSAGE`, and the JSON error has `api_code`.
A command that acts on a request or an owner workflow puts its ID in `request_id` of every JSON error from the point
where it has admitted the ID: `exec`, `status`, `policy deploy`, `policy fund`, `policy activate`, `policy update` and
`wallet setup`. An error before that point has `"request_id": null`: a missing argument, an ID of another form, and for
`exec` an error before its wallet is bound. An owner workflow resumes with the same ID and arguments.
A command that needs the server uses the production origin when `ALLOWIT_URL` is not set, and names the origin when `rail trust` has no key for it.
Output is text, also when piped. Only `--json` selects JSON. `NO_DNA` disables prompts and color and makes `--json` output compact.
`--build-only` prints the unsigned request in the same format. Destructive commands need `--yes` without a terminal.

### Credits

The owner of a policy pays for compute, whatever the outcome. Each request that the agent signs costs the owner one credit: allowed, denied or held for the owner. The model tokens that the request used and the fees that Allowit paid for it are added: a web search's search fee, and the network fee when Allowit's facilitator settles the payment. The sum is rounded down once, to a whole credit. The agent holds no credits and needs none.

- `allowit POLICY_ID help` prints what one request costs the owner, and says when the owner has no credits left.
- The receipt of `exec`, `status` and `call` has a `credits` row: the credits charged, each item and the price list version. A call that is priced by its tokens shows what it used (`decision api 0.24 used`), a fee shows its cost and, for a network fee, the amount and rate (`network fee 0.156156 (0.0011154 <asset> at USD 0.14)`), and `inference` is the whole credits that the request paid for them. A fee that is known only after the payment, such as a settlement's network fee, is a later charge of the same request; `allowit status` shows it. In JSON it is `credits: {charged, tariff, lines, paidBy}`. The CLI reads it from `POST /api/agent/charge` of the policy's server, signed with the agent key; a server that does not answer leaves the receipt without the row.
- A request that Allowit refused after it evaluated it prints the same `credits:` line on stderr, and `error.credits` in JSON: a policy denial (exit 20), a denial of a decision question, a request that waits for its owner, or a failed step. The owner paid for it. A denied request ID keeps its decision: use a new request ID to ask again.
- A refusal that names credits prints the server's code and its title, then the server's own text, which states the cause and what the owner must do, as the `cause:` line, or `error.cause` in JSON ([Errors](#errors)).

| Code | Exit | Meaning | What to do |
| --- | --- | --- | --- |
| `credits_exhausted` | 4 | The owner has less than one credit. Allowit evaluated nothing, signed nothing and charged nothing. | Tell the owner to get credits from Allowit. Then run the same command with the same request ID. |
| `credits_insufficient` | 4 | The policy needed a metered call that the owner's credits do not cover. The request is denied. | Tell the owner to get credits. Then send a new request ID. |
| `allowance_exhausted` | 4 | The analysis allowance of the policy is used up for today. The request is denied. | Tell the owner to raise the allowance in the app, or wait until 00:00 UTC. Then send a new request ID. |
| `evaluation_running` | 4 | The server is evaluating the same request ID now. | Run `allowit status ID --wait 60s`. |
| `credits_unavailable` | 4 | The server's credit ledger did not answer, so the server released no decision. | Run the same command again with the same request ID. |

### Errors

A typed refusal carries a code. For a code with an entry in the error catalogue of Allowit core, the command prints
the entry's title, then the sender's own text as the cause and the step, the same that the app shows:

```text
error: policy_denied: Policy denied
cause: The policy denied this operation: `payment_limit` (PaymentLimitExceeded).
rule: payment_limit
help: https://app.allowit.ai/help/policy_denied
```

- `help:` is the page of the code on the `ALLOWIT_URL` origin. It shows where in Allowit the step is.
- `rule:` and `reason:` are the rule that denied a request and the reason of a refusal, from its details.
- The catalogue gives a cause or a step only for a code that its allow-lists name. Its cause then stands for the
  sender's text on the `cause:` line, its step prints as `fix:`, and `--verbose` prints the server's own text as
  `server:`. With `--json`, `error.message` is the title, and `error.cause`, `error.fix` (when listed), `error.help`
  and `error.detail` (the sender's whole text) follow.
- Only this CLI writes `fix:` and `help:`. A second line of a sender's text starts with two spaces, and its terminal
  control characters print as escapes.
- A check of this CLI before it signs, such as `wallet_differs`, prints its own text as the cause, which names the
  keys and wallets at hand. A code of a newer server that this release does not know prints the server's text and
  `help:`.
- A server of another release than this CLI answers `server_release_differs`: install the CLI that the server
  serves with the install line of its app.

`cli/tests/error_catalogue.rs` fails for a typed code that this CLI names without a catalogue entry.

### Exit codes

| Exit | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Internal error |
| 2 | Invalid command or input |
| 3 | Configuration or unavailable capability |
| 4 | Contract rejection or a typed server refusal |
| 5 | Uncertain. Preserve the request ID |
| 6 | Replayed result |
| 7 | Network unavailable. Retry with the same request ID |
| 8 | The seller of a paid call refused, failed or sent no usable challenge or resource |
| 9 | The seller's price is above `--max-price`; nothing was paid |
| 10 | Owner signature needed |
| 11 | Owner input needed |
| 12 | Pending |
| 20 | Policy denial |
| 130 | Interrupted |

## Source layout

- `src/commands/` owns command arguments, examples and terminal interaction.
- [`src/rails.rs`](src/rails.rs) connects commands to the rails that the SDK registers. Address and amount checks come from the SDK.
- `src/settings/` owns caller configuration, private keys and local request records.
- `src/ctx.rs` resolves caller settings. `src/term.rs` renders output.
- [`templates/policy/`](templates/policy/) contains the policy crate. [`skills/allowit/`](skills/allowit/SKILL.md) is the agent skill: paying within a policy. [`skills/allowit-policy-authoring/`](skills/allowit-policy-authoring/SKILL.md) describes authoring.

Help snapshots live in `tests/snapshots/help/`. They show `<rail>` in place of each registered rail identifier.
Shared tests run once for each registered rail and take every address, asset and profile from the rail's fixtures. A rail skips a test of a feature that it does not serve.
After an intended command change, run `ALLOWIT_UPDATE_SNAPSHOTS=1 cargo test -p allowit-cli --test help`.

## Deploy, activate and export

Owner commands use an explicit named owner key. They do not change the selected agent key.
Pass an independent RPC endpoint with `--rpc-url URL`, or configure it for the selected rail.
Use stable request IDs to resume interrupted owner operations.

1. Generate and review the public policy draft.
2. For a Native wallet, run `policy deploy` with the agent key, the server address and `--amount`, and no executable: one owner transaction creates the agent's wallet account and funds it with the amount plus the network's reserve and a fee float, and the server binds the draft to it. Its fee limit bounds the bid of that transaction. For a contract wallet, supply the reviewed executable and run `policy deploy` with explicit agent and server addresses and `--amount`. The owner signs one transaction: it creates the wallet and moves the amount into it. On a rail whose contract wallet repays its own network fees, a wallet of another asset than the network's native asset also takes `--fee-asset-amount`, the native asset from which it repays them; a rail whose server pays the fees of a wallet's payments refuses that flag. The server uploads the code; the owner signs no upload. For a Custom wallet, build its code first with `policy build`; the server uploads that code, unless the rail runs the policy in a program that its network already holds (see [Wallet kinds and the order of owner commands](#wallet-kinds-and-the-order-of-owner-commands)).
3. Run `policy fund` to add funds to a deployed wallet later.
4. Run `policy activate` for the exact source and parameters.
5. Run `policy export` with the completed activation ID. This saves the verified public profile locally and prints its public descriptor.
6. Select the agent key and wallet. Then use `exec` and `status`.

### Wallet kinds and the order of owner commands

Which commands install a wallet of each kind is the rail's: `rail show` lists the commands that it serves, and a
command that its rail refuses for a kind exits with the rail's reason before anything is signed. The order of the
commands follows the kind of wallet.

- A Native wallet that is an account of the agent: `policy deploy` without an executable creates and funds it, then
  `policy activate` and `policy export`, as in the steps above.
- A Native wallet that is an allowance on a token account of the owner: `wallet setup --asset ASSET --amount AMOUNT`
  opens that token account where it does not exist yet and approves the allowance for the agent and the server. It
  moves no tokens: the owner deposits the asset into the wallet by a transfer of it to the address that the setup's
  output names as `wallet` (its `funding` says so), or later by `policy fund`. A wallet that holds none of its asset
  has nothing to spend: `wallet show` prints a balance of 0 and every `exec` fails. Then `policy generate --kind
  native --installation ID` drafts the policy for that installation, `policy activate` binds it and `policy export`
  saves the profile. `policy fund` moves its amount from the owner's associated token account into the wallet and
  raises the allowance by it, in one transaction that the owner signs; an owner whose account holds less is refused
  with the code `owner_balance_low` before anything is signed. `wallet setup` and `policy fund` answer
  once the ledger has finalized their transaction, which the rail waits for up to its own bound (about a minute).
  A transaction that is still not final then exits 5 and names its hash: run the command again with the same
  request ID, and nothing is signed again while that transaction can still settle.
- A contract wallet (Simple, Standard or Custom): `policy deploy --executable FILE` creates and funds it with one owner
  signature. On a rail whose wallets of one kind run in one program that its network already holds, `FILE` is that
  program's file as the network's wallet template names it: the rail compares its SHA-256 with the template and
  refuses other bytes, and the server uploads nothing. Such a wallet may have no activation and no export: the
  document that `policy deploy` prints selects it for every later owner command, and `policy fund` deposits into it.
  A Custom wallet whose policy the rail runs as rules of such a program takes the output of `policy build --out` as
  `FILE`.

An installed wallet then takes the owner steps of the [treasury workflow](#treasury-workflow) that its rail serves:
`policy update`, `policy verify`, `policy pause`, `policy resume`, `policy withdraw` and `policy close`.
`policy export-pair` prints, for a draft or an installed wallet, what the server evaluates and what the
wallet enforces. `wallet show` prints the wallet's `balance` where the rail reads it.

### Build a Custom wallet

A Custom wallet runs code that is built from the exact policy source. The owner's policy signature binds the
source. This command builds the code and hands it to the server, which uploads it when the owner deploys. The
owner's one creation signature names the code by its hash.

```sh
# From the app: copy the build command that Review and sign shows.
allowit policy build POLICY_ID --ticket TICKET --source-hash SHA256
# With a local owner key: the command reads the ticket and the signed source hash itself.
allowit policy build POLICY_ID --owner-key owner --origin ORIGIN --out wallet.code
```

1. The command reads the source that the server admitted with the build ticket. It compiles nothing unless that
   source has the hash of the source that the owner signed: `--source-hash`, or the hash that the owner session
   reads. The owner signs in to the trusted server key: `--server-key`, or the key that `rail trust` pinned; two
   keys that differ stop the command.
2. The rail of the policy builds the wallet code in `custom-build/` of the configuration directory. The build
   prints the tools that it needs when one is missing (`custom_toolchain_missing`). A rail that runs the policy in
   a program that its network already holds builds its rules with no tool and compiles nothing.
3. The command hands the code to the server, which reports the hash that it computed
   (`custom_code_hash_mismatch` when it differs).
4. `policy deploy` then creates and funds the wallet with one owner signature; the server uploads the code first. A
   rail that runs the policy in a program that its network already holds uploads nothing: the code that the build
   prints is the policy's rules for that program, and the creation names that program's code.

The command prints the `code hash`. A revised policy source needs a new build.

For an account policy drafted for an installation, configure native roles with `wallet setup` before activation. The owner names the asset of the wallet with `--asset` and, for an issued asset, `--asset-issuer`: every setup needs it. The question names the network, that asset and the amount of `--amount`, and the setup signs and resumes only for that asset. What the setup does with the amount on the ledger is the selected rail's, and the rail's documents state it: one rail moves the amount from the owner's account into the wallet, another approves it as the wallet's allowance and moves nothing. A server's wallet template that names another asset is refused with the code `asset_mismatch`, and the refusal names both assets; a setup that the request ID signed before for another asset is refused too.
The selected capability validates addresses, fee units, executable format and native signing intent.
Use each command’s `--help` for its required files and flags.
`policy owner-status ID` reads original owner receipts without the owner key or a new signature.
`policy deploy`, `policy fund` and `policy owner-status` print each owner transaction: its `action`, `transactionHash`, `ledger`, `status` and the rail's `explorer` link.
With `--json`, `policy deploy` and `policy fund` list these facts under `receipts`, and `policy deploy` keeps the document that the next owner command reads.
A funding outcome reports the refill and may not hold the policy: later owner commands read the document of the deployment or of the last update.

Public profile versions are immutable. A new export does not replace a profile retained for historical status.
If several profiles match, use `wallet use ADDRESS --profile VERSION` to select one explicitly.
Imports never infer approved source from an address. Native imports validate portable administrator consent, the independent server pin and current native authority.

## Treasury workflow

A treasury owner delegates payments under a policy, changes its limits when obligations change and checks the
wallet on the ledger at each step. This section is the reference walkthrough. Each command works on every rail that
supports it; a rail without a step exits 3. `DRAFT` is the document that `policy generate` prints with `--json`.
`WALLET` is the document that `policy deploy` or `policy update` prints with `--json`: each of them selects the
installed wallet for the next owner command. `policy fund` changes no value of the wallet, so its output is not a
`WALLET`: keep the document of the deployment or of the last update.

```sh
# 1. Generate the treasury policy. Review its params in asset units and its two placements.
allowit --json policy generate --owner-key owner --origin ORIGIN --kind standard --new-wallet \
  'Let my agent pay the data vendor ADDRESS at most 1 per payment and 5 per day' > draft.json
allowit policy params show draft.json
allowit policy export-pair draft.json

# 2. Change typed values of the draft before you sign anything. The server checks each value.
allowit --json policy params set draft.json daily_spending_limit 3 \
  --owner-key owner --origin ORIGIN > draft-2.json

# 3. Deploy the reviewed wallet, fund it and verify it on the ledger.
allowit --rpc-url URL --json policy deploy draft-2.json --owner-key owner --origin ORIGIN --agent-key agent \
  --server ADDRESS --executable wallet.code --request-id deploy-0001 --fee-limit FEE --yes > wallet.json
allowit --rpc-url URL --json policy fund wallet.json --owner-key owner --origin ORIGIN \
  --request-id fund-0001 --amount 20 --fee-limit FEE --yes
allowit --rpc-url URL policy verify wallet.json --owner-key owner

# 4. Activate, export the public profile and let the agent operate within the policy.
allowit --rpc-url URL --json policy activate wallet.json --owner-key owner --origin ORIGIN --request-id activate-0001 --yes
allowit --rpc-url URL --json policy export wallet.json --owner-key owner --origin ORIGIN --activation-id activate-0001
allowit keys use agent && allowit wallet use WALLET_ADDRESS
allowit --rpc-url URL exec --op transfer --to ADDRESS --amount ASSET:0.2 --request-id pay-0001 --wait 5m

# 5. Change a value of the active wallet with one owner signature, then verify again.
allowit --rpc-url URL --json policy update wallet.json daily_spending_limit 1 --owner-key owner --origin ORIGIN \
  --request-id update-0001 --fee-limit FEE --yes > wallet-2.json
allowit --rpc-url URL policy verify wallet-2.json --owner-key owner
allowit --rpc-url URL --json policy export wallet-2.json --owner-key owner --origin ORIGIN \
  --activation-id update-0001 > profile-2.json
allowit --rpc-url URL wallet import profile-2.json
allowit wallet use WALLET_ADDRESS --profile VERSION
```

`policy params show` prints each param of a draft or wallet document in the unit of its asset.
`policy export-pair` prints the two placements of the policy: `host` is what the server evaluates before it signs,
the complete source with every rule, evidence function and param; `native` is what the wallet kind enforces on each
operation. A `native` or `simple` wallet enforces no rule itself, a `standard` wallet enforces the ordered standard
rules, and a `custom` wallet enforces its compiled source. Evidence functions always stay with the server.

`policy params set` takes each key with its value in human units, such as `3` for an amount of the asset or
`2026-12-31` for an expiry. The CLI parses the values before any key or network access, and the server checks them
again. `policy revise` sends one change in the owner's words; the model can change the source. Both print the next
draft and work only on an unsigned draft.

`policy update` changes values of an active wallet. The CLI reads the installed configuration revision through the
owner's RPC, reconstructs the exact update from `WALLET` and the new values, and signs the server's step only when it
is that update. The wallet keeps its recorded usage and its request nonce: an update neither raises nor resets what
the policy has spent. A request that the agent prepared before the update is stale; the agent sends it again.
Resume an interrupted update with the same `--request-id` and arguments: the CLI sends the saved signed step and
asks for no second signature. A resumed update keeps the values of its first run, also when a new expiry among
them has passed since: the server checks an expiry against its clock when it prepares a new step. `--expected-revision N` refuses the update when the wallet is at another revision.
The printed document selects the wallet with its new values, and its request ID exports the updated public profile
as an activation ID does. The profile cache then holds the profile from before the update and the updated one:
`wallet import` prints the `version` of the updated profile, and the agent selects it with
`wallet use ADDRESS --profile VERSION`. A typed server refusal, such as `param_out_of_range` or `update_unavailable`, exits 4.

`policy verify` reads the wallet through the owner's RPC, without the server and without a signature. It compares
`WALLET` with the ledger: the executable, the source binding, the rules, the params, the wallet kind, the owner,
agent and server, the asset and the policy instance. It prints each comparison and the state that it read: the
configuration revision, the pause flag, the installed params and the counters (`spentTotal`, `spentDaily`,
`spentDay`, `calls` and `nonce`). `countersFrom` is `ledger` when the wallet records its usage and `server` when the
server records it. The command exits 0 when every comparison matches and 5 when the ledger differs from the
document, for example when `WALLET` is the document from before an update.

`policy pause`, `policy resume`, `policy withdraw` and `policy close` are the owner's steps on an installed wallet.
They need no Allowit server. The rail builds each transaction of a step from `WALLET` and the owner's RPC
endpoint and states it: the network, the wallet, the agent key that it removes or adds, the amount and the owner
who receives it. The CLI asks the owner to confirm that statement, the owner key signs the transaction, and the
CLI sends it to the network and reads its receipt there. `--yes` confirms each statement, and stderr shows it.
Without `--yes` and without a terminal, the command exits 2 before it reads a key or the network. The CLI signs in to no server and
sends it nothing; it reads the server key that `rail trust` pinned from the local settings, to check `WALLET`
against it. To stop a wallet and take the funds back, pause it, then withdraw:

```sh
allowit --rpc-url URL policy pause wallet.json --owner-key owner --request-id pause-0001 --fee-limit 100000 --yes
allowit --rpc-url URL policy withdraw wallet.json --owner-key owner --request-id return-0001 --fee-limit 100000 --yes
```

`policy pause` ends the agent's payments, and `policy resume` allows them again. `policy withdraw` returns
`--amount AMOUNT` of the installed asset to the owner. Without `--amount` it returns every spendable unit of the
installed asset; from a contract wallet that repays its own fees it also returns, as a second transaction, the
network's native asset that the wallet holds for them. The wallet stays, and a Native wallet account keeps its reserve. `policy close` closes a Native
wallet account: what it holds returns to the owner, and the account leaves the network. A contract wallet closes only where its rail closes it: what it holds returns to
the owner first; a rail that keeps its contract wallets refuses the step before anything is signed. A step whose result the ledger
already shows, under a new request ID, is the rail's: one rail signs and sends nothing and lists no transaction,
another refuses the step before anything is signed and exits non-zero with its reason, such as a wallet that is
paused already, running already, closed already or holds nothing to return. A script that pauses and then
withdraws reads such a refusal of the pause and still runs the withdraw. `--fee-limit` bounds the fee of each transaction, in the rail's base units.
Run an interrupted step again with the same `--request-id` and arguments. When the owner key already signed a
transaction, the CLI sends that saved transaction again and asks nothing: this includes a transaction that the
endpoint rejected. The CLI builds another transaction, and asks the owner again, only when none was signed, or
when the saved one is past its time bound and either was never sent or the network proves that it never applied. `policy owner-status ID` reads its receipts. A rail without these
steps exits 3.

## Owner capabilities and native policy binding

The shared Core admin traits describe deployment, pause and full-balance recovery capabilities.
Rail libraries prepare native arguments, trusted reads and unsigned transactions.
Preparation returns native transaction bytes and required authorizers. The caller reviews and signs the exact transaction.
SDK engine controls submission and original-hash recovery. Keys remain with the caller.

Portable policy source uses `pub fn execute(ctx: &AllowitContext) -> allowit::Result`.
Owner params supply configuration. Authenticated request facts and committed state come from the host and rail.
See the [portable policy reference](../docs/policy-reference.md) and the selected rail's vendor plugin.
