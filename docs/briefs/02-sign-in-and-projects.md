# Brief: Sign in and projects

Product map: 2
Depends on: 1

## Problem

Every division of the company shares one server. Without its own accounts, projects and limits, one division sees and
fills up what belongs to another, and people who left still have a password.

## What it brings

- Sign in with the company's OIDC provider, found from its address alone, or with LDAP or Active Directory.
- A second factor for local accounts and for LDAP. With OIDC the provider asks for it.
- Organisation, projects and members. A role in a project comes from a person or from a group of the directory.
- Quotas for each project: CPUs, memory, disk, number of VMs, later sandboxes and GPUs. Usage beside the limit.
- API keys on a screen: made for one project with a role and an end date, shown once, withdrawn at once.
- A local administrator for the first day and for when the provider is away, with recovery codes.

## Not in it

SAML (later). Requests that somebody has to approve (later). Own policies written by a customer: the roles are fixed
at first. The screen for the audit log is feature 20; the recording is there from feature 1.

## Screens

Sign-in with the ways that are set up; first set-up; providers with a test sign-in; project switcher; members; quotas;
API keys; own account with second factor and sessions.

```
Project: Finance            [ Members | Quotas | API keys ]
CPUs     ███████░░░  28 of 40       Memory  ████░░░░░░  64 of 160 GiB
Disk     █████████░  1.8 of 2 TiB   VMs     12 of 50
Members  ana (admin) · group "fin-dev" (developer) · budi (viewer)     [ Add ]
```

## How it is built

One user, group and session whatever way was used ([ADR-0021](../plan/adr/0021-direct-ldap-sign-in.md)); a user is
known by issuer and subject, never by e-mail. The browser holds only a session cookie, as in feature 1. Rights:
[ADR-0007](../plan/adr/0007-identity-and-authorization-oidc-cedar.md) names Cedar. A quota is checked and taken in the
same transaction as the thing that uses it. Detail: [08](../plan/08-api-sdk-auth-tenancy.md) §3 to §5.

## Risks, and what to try first

- Every endpoint of feature 1 changes from one built-in project to many. Do that first, with the sweep that attacks
  every endpoint as another project.
- Directories differ: nested groups, referrals, certificates of an own authority. Try against a real Active Directory
  and OpenLDAP before the screens are drawn.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 2.1 | One organisation for each installation, or several | One. Divisions are projects. The API has the level, so that several can come with feature 34 | yes, 31 December 2026 |
| 2.2 | Must the local administrator have a second factor | Yes, always. It is the account that can do everything when the provider is away | open |
| 2.3 | A project without a quota set | It gets a default quota that the administrator chooses at set-up, never "no limit" | open |
| 2.4 | Cedar now, or only the fixed roles | Fixed roles in code behind one check, as it is built now. Cedar when a customer needs own rules. This changes ADR-0007 and v1.md, which name Cedar | open |
