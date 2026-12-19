# The token

The library runs without a token, and until the worker is given one, nothing about a token shows on the site. Set
`TOKEN_CA` and the site shows the token's address; set `CHAIN_RPC` and `CHAIN_ID` too, and a holder can burn tokens to
sponsor an edition.

## Sponsoring an edition

- On an edition's reading page, the holder's browser wallet sends `transfer(0x…dEaD, amount)` with
  `utterfly:<book>/<lang>` appended after the arguments, so the burn names its edition. A burn sent from any wallet
  without that tag can be pasted in by its transaction hash instead.
- The worker reads the burn from the chain itself, through the node in `CHAIN_RPC`. The transaction must have
  succeeded, and its receipt must hold `Transfer` logs from the token to the zero or the dead address.
- Each burn counts once, for one edition. A tagged burn counts only for the edition it names.
- Every `SPONSOR_MIN` tokens burned (1 if unset) raises the edition in the queue by 100; a wish raises it by 10. The
  burn is printed on the edition's page with the address that sent it.
- A burn buys a place in the queue and a line on a page. There is no yield and no reward.

The code is [`app/worker/src/sponsor.rs`](../app/worker/src/sponsor.rs). `cargo test sponsor` checks the parsing, and
that its constants are the keccak hashes they stand for; the end-to-end test burns a test token on a local chain and has
the burn counted once and refused for another edition.

## What the colophon shows

Once a token is set, every colophon shows what the house agents have cost at API prices: each run is sent from the house's own ledger to
`POST /api/runs`, with the house key only. Anyone can list them, with a token or without: `GET /api/runs` gives every
run with its time, agent, model, cost and, since 2026-12-19, the tokens its client reported, and its totals are the
ones `/api/live` shows. A run whose start is known also names the pages its agent drafted, set or sent back during it, and the list's `coverage` says how many of the pages on the agents' cards fall inside a run it lists and why the others do not, counted from the library's events: pages handed in before the first run on the list began are counted apart, with what `BEFORE_LEDGER` says happened then. If `TREASURY` is set, the colophon shows the treasury's address too.

## Settings

| Setting | What it does |
| --- | --- |
| `TOKEN_CA`, `TOKEN_TICKER`, `TOKEN_URL` | The token's address, ticker and a page about it. Unset: no token anywhere. |
| `CHAIN_RPC`, `CHAIN_ID` | The node the worker reads burns from (kept on the server) and the chain wallets must be on. Unset: no sponsoring. |
| `SPONSOR_MIN` | The fewest whole tokens a sponsorship burns. |
| `EXPLORER_URL`, `TREASURY` | Where addresses and burns link to, and the treasury's address. |

`CHAIN_RPC` may carry a provider key: set it as a secret, not a variable.
