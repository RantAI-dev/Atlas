# ADR-0021: LDAP and Active Directory as a second way to sign in

- Status: accepted. Adds to ADR-0007
- Date: 2026-12-30
- Deciders: owner

## Context

Many companies have Active Directory and no OIDC provider. ADR-0007 would ask them to install one first.

## Decision

Atlas signs users in through OIDC or directly against LDAP or Active Directory. Both end in the same Atlas user,
the same groups and the same session, so nothing after the sign-in knows which one was used.

With LDAP the password passes through Atlas. It is therefore used for one bind over TLS and never stored or
logged, a connection without a checked certificate is refused, and failed attempts are limited for each account
and address, so that Atlas cannot be used to guess passwords or to lock an account in the directory.

One local administrator remains for recovery, as in ADR-0007.
