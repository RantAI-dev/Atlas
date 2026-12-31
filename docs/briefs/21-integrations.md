# Brief: Integrations

Product map: 21
Depends on: 1, 2, 3, 5, 10

## Problem

A company has its own ways: a pipeline that makes servers, a chat that shouts, a wall with graphs. Atlas has to fit in
without anybody writing a program for it.

## What it brings

- Webhooks: another system is told when something happens; signed, tried again, with a list of what was sent.
- A Terraform provider for VMs, networks, disks and projects. It works with OpenTofu.
- Numbers for Prometheus, with ready graphs for Grafana.
- A page "Connect" that gathers what is there: `atlas`, MCP, keys, SDKs, with lines to copy.

## Not in it

Ready connections to single products. The command, MCP and the API: they come with every feature from the first on.

## Screens

Webhooks with their last deliveries and "Send again"; "Connect".

```
https://ops.example.com/atlas            VM started, VM crashed, disk full
09:12:04   VM crashed    200   84 ms
09:10:51   disk full     503   3 tries, next in 4 min            [ Send again ]
```

## How it is built

The provider is made from the same description as the console's types
([ADR-0022](../plan/adr/0022-one-api-console-cli-mcp.md)). The numbers are those of feature 5 at an address of their
own.

## Risks, and what to try first

- A webhook lets a user make the server call any address, also inside. Reserved addresses are refused and the
  administrator can allow single ones.
- The provider freezes the API: what it uses can no longer change. That is why it comes this late.
- Terraform wants everything to be readable again as it was asked for. Check that on the VM first.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 21.1 | When the API gets its promise not to change | With this feature: version 1, and changes only by adding | open |
| 21.2 | Terraform now, or in stage 2 as ADR-0022 says | Now, as on the map: companies that leave VMware ask for it. This changes ADR-0022, and the API is then fixed earlier | open |
| 21.3 | Is the provider in the public registry | Yes, under the name of the company. It needs an account there | open |
