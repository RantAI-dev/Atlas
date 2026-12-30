# ADR-0023: Features as folders over one platform crate; records as JSON in etcd

- Status: accepted by merging it. Replaces the crate list in [12, §3](../12-repo-layout-and-engineering.md). Adds to ADR-0002
- Date: 2026-12-30
- Deciders: owner

## Context

Plan 12 has about thirty crates in six layers, drawn before there was code. Atlas is written by AI agents, also by
small models. What helps them is one example to copy, one place for each kind of thing, and a check that says what
to do instead. Thirty crates give many places and no example.

## Decision

The layout is the one of the RantAI guidelines' Rust starter, with etcd where that has Postgres:

| Crate | Holds |
|---|---|
| `platform` | What every feature needs: caller and role, store, errors, checks, lists, time. Knows no feature |
| `features` | One folder per feature, all with the same four files |
| `atlasd` | Settings, logs, start-up, the routes put together |
| `architecture` | Tests that fail when code leaves this shape |

A new crate needs a reason that a folder cannot meet: another process with other rights (the privileged executor),
`unsafe` code, or a client that ships on its own (the command line). The owner adds it to the list in `architecture`.

**Records.** A record is a Rust type with `impl Record`, kept as one JSON value of at most 256 KiB. Its key holds the
project, so a read cannot forget whose record it wants. A value that only one may have gets a key of its own.

**Changes.** `transact!` reads at one moment, and writes only if nothing it read has changed since; otherwise it runs
again. So a rule holds when two people act at once, also with several servers. There are no locks to forget.

**New fields.** A field added later needs `#[serde(default)]`, because older records do not have it.

## Consequences

- A rule about many records (how much memory is given out) needs one record that holds the sum: a transaction has
  no list. The capacity slice of *Run a VM* is the first to need it.
- When a build becomes slow, a feature can become a crate of its own; its folder moves as it is.
- `etcd-client` compiles its protocol with `protoc`. `scripts/get-tools.sh` fetches one pinned version.

## How it is kept true

`rust/crates/architecture` checks the crates, the folders and what a feature may not do, and tries each rule on wrong
code. The sweep attacks every endpoint. Two things come with the first feature, in the first slice of *Run a VM*:

- A check that a new field has a default. It needs stored records of an older version to read.
- `Idempotency-Key` (ADR-0006). Until then, somebody who repeats a create after a 504 can make a second record.
