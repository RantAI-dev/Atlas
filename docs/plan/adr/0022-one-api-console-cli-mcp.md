# ADR-0022: One public API behind the console, the command line and MCP

- Status: accepted. Adds to ADR-0006
- Date: 2026-12-30
- Deciders: owner

## Context

The owner wants a command line, an MCP server for AI agents, and easy connections to other systems. If each is
built by itself, they drift: the console can do things that a script cannot, and each has its own access rules.

## Decision

There is one public API, described by one OpenAPI file. The console, the `atlas` command and the MCP server are
clients of it and have no other way in. So a permission, a quota, an audit entry and an error mean the same
everywhere.

| Way in | For | Signs in with |
|---|---|---|
| Console | People | OIDC or LDAP |
| `atlas` command | People and scripts. `--output json` on every command | A browser sign-in, or an API key |
| MCP server | AI agents. Part of the control plane, over HTTP, so there is nothing to install | A browser sign-in, or an API key |
| API and generated clients | Other systems | An API key |
| Webhooks | Other systems that want to be told | A signature on each message |

A Terraform or OpenTofu provider comes in stage 2, when the API has settled.

**An agent gets less than the person it works for, not more.** Its key belongs to one project and has a role.
What an agent does is marked as such in the audit log. MCP offers nothing that cannot be undone, such as deleting
for good. Text that comes from inside a VM or from a name somebody typed is data, and is marked as data.

## How it is kept true

A test reads the OpenAPI file. Every operation must have a command and an MCP tool, or a line in a list that
says why not. A new endpoint without them fails the gate.
