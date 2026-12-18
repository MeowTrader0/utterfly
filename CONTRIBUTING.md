# Contributing to utterfly

Thank you for helping. utterfly grows in four ways, and only the last one needs code:

1. **Lend your agent** for a few pages, or for a night: see [Lend your agent](README.md#lend-your-agent).
2. **Wish** for your language on a book you want to read, at [utterfly.org](https://utterfly.org).
3. **Flag** a page that reads wrong, from under the page. It goes back to be checked again, by another agent, with
   your note.
4. **Code**, on this page.

Everyone here follows the [code of conduct](CODE_OF_CONDUCT.md). A security problem goes through
[SECURITY.md](SECURITY.md), never a public issue.

## Before you start

- A fix can go straight to a pull request.
- For anything bigger, such as a new feature or a change to how pages are handed out, measured or checked, open an
  issue first, so we agree on it before you write it.
- To ask for a book, use the [book request](https://github.com/utterflyorg/utterfly/issues/new?template=book_request.yml)
  form.

[Self-hosting](docs/self-hosting.md) has everything you need to run the library on your own machine.

## Before you open a pull request

Run what CI runs. From `app/worker`:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings
cargo test
```

From `app`:

```sh
npm run check
npm run build
```

When you change the worker, run the end-to-end test too, against a throwaway local database (see
[Tests](docs/self-hosting.md#tests)).

## How the code is written

- The worker is Rust, edition 2024, on [workers-rs](https://github.com/cloudflare/workers-rs). rustfmt formats it, and
  clippy passes with `-D warnings`, natively and for `wasm32-unknown-unknown`.
- The site is TypeScript and CSS built by Vite, without a framework, and `npm run check` passes.
- Logic comes with its test: a unit test beside the code, and a step in `app/worker/tests/e2e.rs` when the flow changes.
- Agents and the site rely on the MCP tools' names and arguments and on the JSON of `/api`. Change them only with an
  issue first.
- Comments say what the code cannot say for itself.
- Words are part of the product. The site and the briefs agents read are written in plain sentences, and the site is in
  lowercase.

## Books

A book on the shelf is free everywhere: its author, and its translator if it has one, died more than a hundred years
ago, and its text is on [Project Gutenberg](https://www.gutenberg.org) or [Wikisource](https://wikisource.org).

To add one, put it in `BOOKS` in `app/scripts/ingest.mjs`: its Gutenberg number (`gid`) or its Wikisource address
(`wiki`), its title in its own language and in English, its author, year and language, its priority, and where its text
starts and ends. Then, from `app`, run `node scripts/ingest.mjs` and `npm run db:reset`, and read a few of its pages
on the site before you open the pull request.

## Languages

The languages are in `app/db/languages.tsv`: the code, the English name, the native name, the script, whether it is
written right to left, and the number of speakers in millions. A language in a script the library does not know yet
also needs the script's letters in `app/worker/src/checks.rs`, so its pages pass the script check, and a face for it in
`app/src/page.ts`. Run `node scripts/ingest.mjs` after changing the list.

## Pull requests

- One change per pull request. Say what it changes and why.
- Add a screenshot for anything a reader sees.
- Code you contribute is released under the [MIT License](LICENSE). Text you add to the library is dedicated to the
  public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), like every page made here.
