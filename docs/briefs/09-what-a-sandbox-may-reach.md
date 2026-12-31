# Brief: What a sandbox may reach

Product map: 9
Depends on: 3, 6

## Problem

An agent that reads a poisoned web page can be talked into sending the company's data away. And to use a service it
needs a key, which it can then lose.

## What it brings

- An allow list of sites and addresses for a project, a template or one sandbox; changed while it runs.
- A log of what was refused and why, with a button to allow it.
- Secrets that are used without being seen: Atlas adds the key to requests for one site, and the sandbox never has it.
- A way to chosen VMs and private networks of the same project.

## Not in it

Looking for company data in what is sent. Rules for VMs: feature 17.

## Screens

The rules in plain sentences; "Try an address" that says which rule decides; what was refused; secrets, by name only.

```
Rules for: billing-agent                                            [ Add rule ]
1  Allow   api.example.com        and add the key "Example API"
2  Allow   pypi.org, files.pythonhosted.org
   Refuse everything else         37 refused today                      [ Show ]
```

## How it is built

[06](../plan/06-networking.md) §3 and §4: a filter in the kernel at the sandbox's network card, and a proxy that reads
web requests for rules by name and for adding keys. When the proxy is away, nothing goes out.

## Risks, and what to try first

- To add a key, the proxy opens the encrypted connection, and the sandbox has to trust its certificate. Some programs
  bring their own list. Try the ten most used SDKs.
- A name can be made to point into the company's network after it was checked. The proxy checks the address it connects
  to. Attack this first.
- Who may use a secret must not be able to choose where it goes.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 9.1 | What a new project may reach once there are rules | The administrator chooses at set-up: "internet open" or "only listed sites". Suggest the second | open |
| 9.2 | Who ties a secret to a site | Administrators of the project. Developers only use it | open |
| 9.3 | How long refused requests are kept | 30 days | open |
