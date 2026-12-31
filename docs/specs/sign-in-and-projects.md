# Spec: Sign in and projects

Feature map: `docs/features/sign-in-and-projects.md`

Product map: 2

## Problem and user

Every division of a company shares one Atlas. Without accounts and projects of its own, one division sees, stops and
fills up what belongs to another. Somebody who left the company still knows a password, because Atlas knows nothing of
the company's Google Workspace, Microsoft 365 or Active Directory. With this feature people sign in as they do
everywhere else at work, see only their own projects, and lose their access when the company takes it away.

## Scope

- Sign in with Google Workspace or Microsoft 365, with another OpenID Connect provider, or with Active Directory or
  LDAP. Several of them at the same time.
- Set those up in the console, with a test before anybody depends on it.
- Projects, with members who come in as a person or through a group of the company, and with one of three roles.
- A quota for each project, and how much of it is used.
- API keys on a screen: made with a role and an end, shown once, withdrawn at once.
- A local administrator with a second factor, for the first day and for emergencies.
- See and end one's own sessions; block a person at once.
- `atlas login`: use the command as oneself, without a key.

## Not in scope

The names in *italics* are features of the [product map](../plan/product-map.md).

- SAML. Requests that somebody has to approve. Making or removing people from a list of the company (SCIM).
- Roles or policies that a customer writes. More than one organisation, and any screen that names "organisation".
- Sending e-mail, also for an invitation: *Monitoring and alerts* brings it.
- A screen for everything that was done in all projects, its export, and use over months: *Audit log and usage*.
- The set-up of the first administrator in the installer: *Install*. Until then it is a command on the server.
- Quotas for sandboxes and GPUs: they come with those features. A quota for a person or a group.
- Moving a VM to another project.
- Changing a password of Active Directory, and signing in with Windows without typing one (Kerberos).
- Passkeys and security keys as the second factor.

## Decisions

Stated by the owner on 31 December 2026:

- D1. **One organisation** for each installation. Divisions are projects. The API has the level, so that several can
  come later without breaking anybody.
- D2. **Google Workspace and Microsoft 365 are built and tried first**, because most customers have one of them. Then
  Active Directory and LDAP. All are in this spec, and several can be on at the same time.
- D3. **Somebody who signs in and is in no project** is not given one. A page says so and says whom to ask.
- D4. **Who may do what.** An Atlas administrator makes projects, sets their quotas and sets up the ways to sign in. A
  project administrator adds and removes members and API keys, but cannot change the quota. Developers and viewers are
  as in *Run a VM*.
- D5. **An Atlas administrator sees every project.** Opening a screen or changing something there is recorded, and the
  administrators of that project can see it.
- D6. **What counts against a quota.** CPUs and memory while a VM is on. Its disk always. So starting a VM can be
  refused.
- D7. **A quota can be set below what is used.** Nothing is switched off. The project cannot make or start more until
  it is below again.
- D8. **A new project always has a quota**, never "no limit". The form starts with values that an Atlas administrator
  chose.
- D9. **An API key belongs to its project.** It goes on working when the person who made it has left, so that
  automation does not stop without warning. The project's administrators see that its maker has no access any more.
- D10. **A key has an end**: 90 days unless somebody chooses, at most 365. Its page warns 14 days before. A key cannot
  have a higher role than the person who makes it.
- D11. **Access through groups** works with Microsoft and with directories from the start. Google does not send groups
  at a sign-in, so groups of Google are the last slice and need a permission from the company's Google administrator.
  Adding single persons works with every provider.
- D12. **An invitation** is for a company e-mail address, is bound to the account at its first sign-in, and ends after
  14 days.
- D13. **Atlas asks the provider again every hour** whether the person still has an account. No: the session ends. No
  answer: the session goes on until its 12 hours are over. An administrator can end it at once.
- D14. **Local accounts are only for Atlas administrators**, for the first day and for emergencies. They always have a
  second factor and recovery codes.
- D15. **A second factor for directories** is on from the start and can be switched off by an Atlas administrator.
  With Google and Microsoft, the company sets it there.
- D16. **A project can be deleted only when it is empty**, also of deleted VMs that can still be recovered.
- D17. **Two ways in are two accounts**, also with the same e-mail address. Otherwise whoever controls an address at
  one provider gets what belongs to somebody else.
- D18. **The roles are fixed**: Atlas administrator, project administrator, developer, viewer. They are rules in code
  behind one check. This changes [ADR-0007](../plan/adr/0007-identity-and-authorization-oidc-cedar.md), which names
  Cedar: it comes when a customer needs own rules.

Proposed. Merging this spec accepts them:

- D19. **Who a person is.** The account of the provider, by the id that never changes there: `sub` for Google and
  others, `oid` with the tenant for Microsoft (its `sub` changes when the app is registered anew), `objectGUID` or
  `entryUUID` in a directory. Name and address are only shown, and follow the provider at each sign-in.
- D20. **Which accounts are let in.** For Google those with the same `hd` in the signed answer as the administrator
  had in the test, so nobody has to know which of the company's domains Google puts there; the address alone proves
  nothing ([Google](https://developers.google.com/identity/openid-connect/reference)). For Microsoft it is exactly one
  tenant.
- D21. **What an invitation is compared with.** Google and every other OpenID Connect provider: the address, and only
  when the answer says `email_verified`. A provider that never says so can give access through groups only. Microsoft:
  the name the person signs in with (`preferred_username`), not `email`. A directory: the attribute that the
  administrator chose, normally `mail`. An invitation names the way in when there are several. After the first sign-in
  only the id of D19 counts.
- D22. **Microsoft sends no groups for a person who is in more than 200**
  ([limits](https://learn.microsoft.com/en-us/entra/identity/users/directory-service-limits-restrictions)). Atlas then
  counts none and says so, instead of asking for the right to read the whole directory. The way out is the setting
  "Groups assigned to the application" at Microsoft, and the set-up page explains it.
- D23. **The highest role counts** when somebody has several in one project.
- D24. **Atlas administrators are named one by one**, never through a group: a group that somebody else manages must
  not give away everything. There is always at least one local administrator who is not blocked.
- D25. **The second factor** is a code from an app on the phone ([RFC 6238](https://www.rfc-editor.org/rfc/rfc6238)):
  SHA-1, 6 digits and 30 seconds, which every app can do. The code before and the one after are accepted too, but
  never one that is not newer than the last accepted. It is on only after one code was typed. Set-up gives 10 recovery
  codes, each good for one time. After 5 wrong codes for one person in 15 minutes, more are refused for 15 minutes.
- D26. **Wrong passwords in a directory.** After 4 for one account in 15 minutes Atlas refuses for 15 minutes without
  asking the directory, so that nobody can lock a person out of Windows through Atlas. An administrator can change the
  4. For local accounts the rule of *Run a VM* (E75) stays. In both, capitals and spaces around the name make no other
  account, the 15 minutes start with the last counted try and tries meanwhile do not prolong them, and a right
  password sets the count back. Besides, 60 wrong tries from one network address in 15 minutes, whatever the accounts,
  are answered with `rate_limited`: one password tried on everybody.
- D27. **A key is for a machine.** Whatever its role, it cannot manage members, keys, projects, quotas, people or
  providers. A stolen key can then not make itself a second one.
- D28. **`atlas login`** shows an address and a code; the person confirms it in the browser ([RFC
  8628](https://www.rfc-editor.org/rfc/rfc8628)), because the command often runs on a server without a browser. It is
  a session like the one of the console: the same rights, 12 hours, the same hourly check. It can manage what the
  person can manage. The page shows the network address that asks, and the name of the computer only as what it says
  about itself. The code is 8 letters out of 20; the command asks every 5 seconds and slower when it is told.
- D29. **The project of a request.** A key has one. A person names it: the console has it in the address of the page,
  so that a link opens the right one, and the API takes it in the header `Atlas-Project`. The addresses of *Run a VM*
  stay. The command takes `--project`, then `ATLAS_PROJECT`, then what `atlas project use` chose, then the only one
  there is; an MCP tool has it as an argument.
- D30. **What changes in *Run a VM*.** Its `admin` becomes two: an Atlas administrator adds and removes images, which
  every project uses; a project administrator deletes a VM for good. Its built-in project becomes the first project,
  "Default", with its VMs and keys; a key that was `admin` is now one of a project administrator. `atlasd account`
  makes only Atlas administrators from now on. Local accounts with another role stop working: there is no release yet,
  so only test servers have them.
- D31. **Blocking** ends all sessions of a person and refuses new ones. Membership and VMs stay, and so do the keys
  the person made; the page lists those beside the block, because they are the usual thing to forget.
- D32. **A quota** has four whole numbers: CPUs, memory in GiB, disk in GiB, and VMs. Use is added up exactly, in MiB
  for memory. What counts as "on" is the same as in D6 of *Run a VM*. Memory is what the VM was given, without the
  extra for QEMU. A deleted VM counts for its disk and not as a VM. The sum of all quotas may be more than the server
  has; the page says so.
- D33. **Secrets** (client secret, password of the directory account, refresh tokens, second factors) are encrypted in
  the store with a key that is only in a file on the server, are never shown again, and are never in a log. In a form
  that changes a way to sign in, a secret that is left out stays as it is; an empty one is refused.
- D34. **MCP** takes an API key, or a person who signed in through the browser the same way. It reads projects,
  members and quotas and changes none of them: an agent hands out no access. What D13 of *Run a VM* keeps from MCP is
  kept from it with every key and every role.
- D35. **How a sign-in through a provider is kept safe.** Atlas starts it, remembers it on the server for 10 minutes
  and for one use, and ties it to the browser that started it: state, nonce, PKCE with S256, the provider, and where
  to go back to. The issuer in the answer is compared exactly. The test of an administrator goes the same way and
  leaves neither a person nor a session behind.
- D36. **How the hourly check asks.** Google, Microsoft and others: with the refresh token, which is replaced each
  time; "not valid any more" ends the session, every other failure counts as no answer. A directory: Atlas looks the
  person up with its own account and sees whether the entry is still there, not disabled and not ended; it never keeps
  a person's password. The checks of many people are spread over the hour. Groups are read anew at the same time.
- D37. **A group is known by the id** that never changes at the provider: the object ID at Microsoft, the id at
  Google, `objectGUID` or `entryUUID` in a directory. Its name is only a label.
- D38. **The name for signing in to a directory** is one attribute, chosen at the set-up: `sAMAccountName` for Active
  Directory and `uid` for others. Atlas looks for it with its own account and then checks the password of the entry it
  found, so that a person who was moved is found all the same. More than one entry is a refusal.
- D39. **What is recorded of an Atlas administrator in a project they are not a member of:** once for each session
  that they went in, every opened screen, and every change. Reading a list is not recorded each time.
- D40. **An invitation** can be cancelled, or replaced by one with another role. A blocked person can be added; the
  page says that they are blocked, and it takes effect when they are unblocked.

New error code: `quota_exceeded` (409, `details` say which number, how much was asked and how much is free).

## Who may do what

An Atlas administrator can do everything in every column. "-" is refused with `permission_denied`; a project one is not
in answers `not_found`.

| What | Viewer | Developer | Project administrator | API key |
|---|---|---|---|---|
| See VMs, members, quota and its use | yes | yes | yes | yes |
| Make, change, start, stop, delete, recover a VM; open its screen | - | yes | yes | developer or higher |
| Delete a VM for good | - | - | yes | administrator |
| See the API keys (never the key itself) | - | - | yes | - |
| Members, invitations, groups, API keys: add, change, remove | - | - | yes | - |
| Name of the project | - | - | yes | - |
| Make or delete a project, change a quota | - | - | - | - |
| Ways to sign in, people, Atlas administrators, images | - | - | - | - |

## Design

- Kind: new flow. The images below are approved by merging this spec. The names and numbers in them are made up.
- They are made with the parts and colours of the console (`web/DESIGN.md`). Images ending in `-light` show the light
  theme and `-phone` a screen of 390 pixels wide. The page they were made from is thrown away; its code is not used.
- Three parts are new for `web/src/ui/`: a dialog, a menu to choose from, and the bar that shows use against a limit.
- Loading, failed and "show more" look as in *Run a VM*. Another OpenID Connect provider has the form of Microsoft,
  with the address of the provider in place of the tenant.

**Sign in**

| Image | What it shows | Examples |
|---|---|---|
| [sign-in](sign-in-and-projects/sign-in.webp), [light](sign-in-and-projects/sign-in-light.webp), [phone](sign-in-and-projects/sign-in-phone.webp) | The ways that are switched on, and the local administrator | E1 |
| [sign-in-directory](sign-in-and-projects/sign-in-directory.webp) | With the name and password of a directory | E29 |
| [sign-in-way-down](sign-in-and-projects/sign-in-way-down.webp) | One way does not work now, the others do | E9 |
| [sign-in-other-company](sign-in-and-projects/sign-in-other-company.webp) | An account of another company | E5 |
| [sign-in-blocked](sign-in-and-projects/sign-in-blocked.webp) | The account is blocked | E42 |
| [sign-in-directory-locked](sign-in-and-projects/sign-in-directory-locked.webp) | Too many wrong passwords | E33 |
| [no-project](sign-in-and-projects/no-project.webp), [phone](sign-in-and-projects/no-project-phone.webp) | Signed in, and in no project | E15 |

**Second factor**

| Image | What it shows | Examples |
|---|---|---|
| [factor-setup](sign-in-and-projects/factor-setup.webp), [phone](sign-in-and-projects/factor-setup-phone.webp) | Set up the app | E29, E35 |
| [factor-code](sign-in-and-projects/factor-code.webp) | The code is asked for | E29 |
| [factor-code-wrong](sign-in-and-projects/factor-code-wrong.webp) | A wrong code | E36 |
| [factor-recovery-codes](sign-in-and-projects/factor-recovery-codes.webp) | The recovery codes, shown once | E35 |
| [factor-recovery-used](sign-in-and-projects/factor-recovery-used.webp) | In with a recovery code | E37 |

**Ways to sign in**

| Image | What it shows | Examples |
|---|---|---|
| [ways-empty](sign-in-and-projects/ways-empty.webp) | None yet | E1 |
| [ways](sign-in-and-projects/ways.webp), [light](sign-in-and-projects/ways-light.webp) | The list, one with a secret that ends soon | E9, E13, E39 |
| [ways-google](sign-in-and-projects/ways-google.webp), [phone](sign-in-and-projects/ways-google-phone.webp) | Add Google Workspace | E1, E82 |
| [ways-google-no-domain](sign-in-and-projects/ways-google-no-domain.webp) | Atlas has no public domain name | E3 |
| [ways-microsoft](sign-in-and-projects/ways-microsoft.webp) | Add Microsoft 365 | E1, E6, E82 |
| [ways-directory](sign-in-and-projects/ways-directory.webp) | Add Active Directory or LDAP | E29, E38 |
| [ways-directory-certificate](sign-in-and-projects/ways-directory-certificate.webp) | The certificate is not trusted | E30 |
| [ways-test-worked](sign-in-and-projects/ways-test-worked.webp) | The test succeeded, now it can be switched on | E1, E2 |
| [ways-test-failed](sign-in-and-projects/ways-test-failed.webp) | The test failed, and why | E2, E4 |
| [ways-switch-off](sign-in-and-projects/ways-switch-off.webp) | Switching off, and how many people use it | E13 |

**Projects**

| Image | What it shows | Examples |
|---|---|---|
| [switcher](sign-in-and-projects/switcher.webp) | The menu of projects | E46, E50 |
| [projects](sign-in-and-projects/projects.webp), [light](sign-in-and-projects/projects-light.webp), [phone](sign-in-and-projects/projects-phone.webp) | All projects, for an Atlas administrator | E55, E60, E77 |
| [project-new](sign-in-and-projects/project-new.webp) | Make a project | E46 |
| [project-new-taken](sign-in-and-projects/project-new-taken.webp) | The name is taken, and a number is wrong | E47, E63 |
| [project-delete-refused](sign-in-and-projects/project-delete-refused.webp) | It is not empty | E51 |
| [project-delete](sign-in-and-projects/project-delete.webp) | It is empty | E51 |
| [as-administrator](sign-in-and-projects/as-administrator.webp) | An Atlas administrator in a project they are not in | E53 |

**Members**

| Image | What it shows | Examples |
|---|---|---|
| [members](sign-in-and-projects/members.webp), [light](sign-in-and-projects/members-light.webp), [phone](sign-in-and-projects/members-phone.webp) | People, a group and invitations | E16, E17, E24 |
| [members-viewer](sign-in-and-projects/members-viewer.webp) | A viewer: nothing to press | E54 |
| [members-add](sign-in-and-projects/members-add.webp) | Add a person | E16, E22 |
| [members-invited](sign-in-and-projects/members-invited.webp) | The text to send | E16 |
| [members-add-group](sign-in-and-projects/members-add-group.webp) | Add a group of Microsoft | E23 |
| [members-conflict](sign-in-and-projects/members-conflict.webp) | Somebody who is in already | E20 |

**Quota**

| Image | What it shows | Examples |
|---|---|---|
| [quota](sign-in-and-projects/quota.webp), [phone](sign-in-and-projects/quota-phone.webp) | What is used | E56 |
| [quota-over](sign-in-and-projects/quota-over.webp), [light](sign-in-and-projects/quota-over-light.webp) | More than allowed | E60 |
| [quota-change](sign-in-and-projects/quota-change.webp) | Set below what is used | E60 |
| [vm-over-quota](sign-in-and-projects/vm-over-quota.webp) | A VM that does not fit | E57 |

**API keys**

| Image | What it shows | Examples |
|---|---|---|
| [keys-empty](sign-in-and-projects/keys-empty.webp) | None yet | E65 |
| [keys](sign-in-and-projects/keys.webp) | One whose maker has no access any more, one that ends soon | E65, E69, E71 |
| [key-new](sign-in-and-projects/key-new.webp) | Make a key | E65, E66 |
| [key-made](sign-in-and-projects/key-made.webp), [light](sign-in-and-projects/key-made-light.webp) | The key, shown once | E65 |
| [key-withdraw](sign-in-and-projects/key-withdraw.webp) | Withdraw a key | E70 |

**People and sessions**

| Image | What it shows | Examples |
|---|---|---|
| [people](sign-in-and-projects/people.webp) | Everybody who has signed in | E77 |
| [person](sign-in-and-projects/person.webp) | One person | E42 |
| [person-block](sign-in-and-projects/person-block.webp) | Block a person | E42 |
| [person-blocked](sign-in-and-projects/person-blocked.webp) | Blocked, and the keys that still work | E42, E69 |
| [account](sign-in-and-projects/account.webp) | One's own sessions | E43 |

**The command**

| Image | What it shows | Examples |
|---|---|---|
| [command-login](sign-in-and-projects/command-login.webp) | `atlas login`, and a VM over the quota | E57, E73 |
| [command-allow](sign-in-and-projects/command-allow.webp), [phone](sign-in-and-projects/command-allow-phone.webp) | The page that asks | E73, E74 |
| [command-allowed](sign-in-and-projects/command-allowed.webp) | After yes | E73 |
| [command-old](sign-in-and-projects/command-old.webp) | The code is too old | E74 |

## Examples of done

One row is one situation and what must then be true. The id is never reused: tests name it. "The provider" in a flow
is one that the tests run themselves; Google, Microsoft and a real Active Directory are tried by hand (see Limits).

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E1 | positive | An Atlas administrator chooses a provider, fills in what the page asks, signs in once as a test and switches it on → the sign-in page has its button, and somebody of the company gets in. Nobody typed an address or a domain that Atlas can find itself; the test left no person and no session | verify |
| E2 | negative | Switching on without a test that succeeded with exactly these values → refused. The same after changing a value; until the new test succeeds, the old values stay in use | test |
| E3 | boundary | The console is reached by an IP address or a name like `atlas.local`, and the administrator chooses Google → the page says before anything else that Google accepts only a public domain name; Microsoft and directories are not affected | test |
| E4 | negative | The address of a provider has no HTTPS, a certificate that nobody trusts, another issuer in its answer, or no answer → not saved, and the page says which of these it is | test |
| E5 | negative | Somebody signs in with a private Google account, or one of another company → refused with the domain that is needed; no person is created | verify |
| E6 | negative | Microsoft set up for "any company" (`common`, `organizations`), or an answer from another tenant → refused | test |
| E7 | negative | The provider's answer has a wrong signature, state or nonce, is meant for another app, has expired, or comes a second time → no session, one general message, the reason in the log | test |
| E8 | negative | After the sign-in the address to go back to is on another site → the start page | test |
| E9 | boundary | The client secret has ended → the sign-in page says that this way does not work now and the others do; the administrator's page says why. An end that was noted is announced there 30 days before | test |
| E10 | boundary | One e-mail address, once through Google and once through the directory → two people; the second has nothing of the first | test |
| E11 | boundary | Name and address of a person change at the provider → the same person with the same projects, shown with the new name | test |
| E12 | boundary | The app is registered anew at Microsoft, or a person is moved to another folder of the directory → still the same person | test |
| E13 | boundary | A way in is switched off → after a question that says how many people use it, their sessions end within 2 seconds and memberships stay; switched on again, all is as before | test |
| E14 | negative | A way in is removed → only after its name was typed; its people, their memberships and invitations are gone. Keys and VMs stay | test |
| E15 | negative | Signed in and in no project → a page says so, with the account they are signed in as and whom to ask; every request for a project → `not_found` | verify |
| E16 | positive | A project administrator adds somebody by e-mail address → the page says that Atlas sends no e-mail and gives a text to send; that person signs in for the first time and is in the project with that role | verify |
| E17 | boundary | An invitation is used one minute before its 14 days are over → works; one minute after → not, and the list says that it ended and offers to make it anew | test |
| E18 | boundary | The address was typed with capitals or a space at the end → the invitation is found | test |
| E19 | positive | The person has signed in to Atlas before → is in the project within 2 seconds, without an invitation | test |
| E20 | negative | Somebody is added who is a member or invited already → `conflict`; the role they have stays | test |
| E21 | negative | The answer of Microsoft has an `email` that was invited, but the person signs in with another name; Google or another provider does not say that the address is verified → the invitation is not used, and no person gets the project | test |
| E22 | negative | A project administrator looks for people of the company → no list and no suggestions, only a whole address can be added; the page then says "in" or "invited" and nothing else about the person | test |
| E23 | positive | A group of the company gets a role → whoever is in it has the role at the next sign-in or hourly check | verify |
| E24 | boundary | Viewer as a person and developer through a group → developer, and the page says through what; the group is taken away → viewer | test |
| E25 | boundary | A person is taken out of the group at the provider → the access is gone within 1 hour, without a new sign-in | test |
| E26 | boundary | Microsoft leaves the groups out because there are more than 200, also for somebody who had access through one an hour ago → no access through groups; access as a person stays; the person and the administrator are told the way out | test |
| E27 | boundary | A group in a group of the directory gives access; two groups that contain each other → an answer all the same | test |
| E28 | boundary | Google as the provider, without the extra permission → groups of Google cannot be chosen and the page says what is missing; with it they work as in E23 to E25 | test |
| E29 | positive | Somebody signs in with the name and password of Active Directory → sets up the second factor and is in; the next time the code is asked for | verify |
| E30 | negative | The directory is reached without TLS, or with a certificate that is not trusted → not saved, no password is ever sent; the company's own authority can be added | test |
| E31 | negative | The password is empty → refused without asking the directory, which would say yes | test |
| E32 | negative | The name contains `*`, `(`, `)` or `\` → looked for as these characters; nobody else is found | test |
| E33 | boundary | 4 wrong passwords for one account of the directory in 15 minutes → the next tries are refused for 15 minutes and the directory is not asked, from whatever address they come; other accounts are not affected | test |
| E34 | negative | The account is disabled or has ended, the password has to be changed first, or there is no such account → the same message as for a wrong password, after about the same time | test |
| E35 | positive | A local administrator signs in for the first time → sets up the second factor, sees 10 recovery codes once, says that they are kept, and only then gets in | verify |
| E36 | negative | The same code a second time, the code before one that was accepted, or one that is two steps old → refused; the sixth try after 5 wrong ones, also with the right code → refused for 15 minutes | test |
| E37 | boundary | The phone is lost → a recovery code lets them in once, a new phone is set up, and the page says how many codes are left | test |
| E38 | boundary | Phone and codes are lost → for a person of the directory an Atlas administrator resets the second factor; for the last local administrator a command on the server does. Both are recorded | test |
| E39 | boundary | The second factor for directories is switched off and on again → not asked meanwhile, afterwards asked with the phone that was set up. Local administrators are asked all the time | test |
| E40 | boundary | The account is disabled at the provider → sessions of the console and of `atlas login`, and open screens, end within 1 hour | test |
| E41 | boundary | The provider does not answer the hourly check → sessions go on until their 12 hours are over; Atlas asks again every 5 minutes; nobody new gets in that way | test |
| E42 | positive | An Atlas administrator blocks a person → sessions and open screens end within 2 seconds; a new sign-in says that the account is blocked; the page lists the keys the person made. Unblocked → as before | verify |
| E43 | positive | Somebody ends one of their own sessions, or all others, in a list that shows computer, address and time → those are signed out, this one is not | test |
| E44 | negative | The last local administrator that is not blocked is blocked or removed, also when two do it to each other at the same moment → one of them is refused with `conflict` | test |
| E45 | boundary | Rights are taken away from somebody who has a page open → the next request is refused, and the page says so instead of failing | test |
| E46 | positive | An Atlas administrator makes a project with a name and a quota, and names its administrator → that person finds it in the menu | verify |
| E47 | boundary | A name of 60 characters → works; of 61, empty, only spaces → refused. `finance` when there is `Finance`, also at the same moment → `name_taken` | test |
| E48 | negative | A project one is not in, by its id, its address in the console or the header → `not_found`, as for one that never existed; a key with another project in the header too | test |
| E49 | negative | A request of a person without the header `Atlas-Project`, where one is needed → `invalid_request` that names the header | test |
| E50 | boundary | A colleague sends a link to a VM in another project → it opens in that project and the menu shows that one | verify |
| E51 | negative | A project with a VM, or with a deleted one that can still be recovered, is deleted → `conflict` that says what is in it. An empty one → gone with its members, invitations and keys; the name is free | test |
| E52 | boundary | A project is deleted while somebody makes a VM in it → one of the two is refused; there is never a VM without a project | test |
| E53 | positive | An Atlas administrator opens a project they are not a member of → a line says that they are here as Atlas administrator and that it is recorded; the activity of a VM they touch says the same to the project | verify |
| E54 | negative | A project administrator tries to change the quota, make a project or see the ways to sign in → `permission_denied`; the console does not offer it | test |
| E55 | boundary | A member is removed, or leaves → loses access within 2 seconds; VMs and keys stay. A project may have no administrator left; the list of projects says so | test |
| E56 | positive | A member opens the quota of the project → CPUs, memory, disk and VMs, each with what is used and the limit, the same as the API says | verify |
| E57 | boundary | A VM that fills the quota exactly → is made. One CPU more → `quota_exceeded` with the number, asked and free; the form keeps what was typed | test |
| E58 | boundary | Two VMs at the same moment, and the quota has room for one → one is made | test |
| E59 | boundary | A VM is shut down → its CPUs and memory are free for others, its disk is not. Started again when they are taken → `quota_exceeded`, it stays off | test |
| E60 | boundary | The quota is set below what is used → nothing stops, a restart from inside or from Atlas works, a start or a new VM is refused; the page says by how much it is over | test |
| E61 | boundary | The server restarts while a project is over its quota → its VMs that were on come back on | test |
| E62 | boundary | Neither the quota nor the server has room → the answer is about the quota | test |
| E63 | negative | A quota that is empty, negative, not whole, or higher than 1,000,000 → refused; 0 is allowed and means none | test |
| E64 | boundary | A deleted VM is recovered when the number of VMs is full → `quota_exceeded`, it stays recoverable | test |
| E65 | positive | A project administrator makes a key with a name, a role and an end → sees it once, with a line to copy that tries it; the list shows name, role, maker, end and last use, never the key | verify |
| E66 | boundary | An end after 365 days, or in the past, or none sent → refused; the form starts with 90 days. One second after its end → `unauthenticated` | test |
| E67 | negative | A key with a role above one's own → `permission_denied` | test |
| E68 | negative | Any key, also of a project administrator, is used to change members, keys, a quota, a project, a person or a provider → `permission_denied` | test |
| E69 | boundary | The maker of a key is blocked, removed from the project or gone from the company → the key works, and the list says first that its maker has no access any more | test |
| E70 | boundary | A key is withdrawn, or its project deleted → refused within 2 seconds, and what is open through it is closed | test |
| E71 | boundary | A key ends in 14 days → the list and the page of the project say so; in 15 days → not | test |
| E72 | negative | The whole store and all logs are searched after a day of use → no key, password, client secret, refresh token, second factor or recovery code can be read there | test |
| E73 | positive | `atlas login` on a server without a browser → shows an address and a code; the person compares the code, sees the network address that asks, says yes, and `atlas vm list` works with their rights | verify |
| E74 | negative | The code is 10 minutes old, used, or not known → refused. The page says to refuse when one did not start this oneself; "No" ends it on the computer too | test |
| E75 | negative | Somebody who is signed in tries codes of `atlas login` one after the other → refused after 10 wrong ones in 10 minutes; a command that asks more often than every 5 seconds is told to slow down | test |
| E76 | negative | A list of the MCP tools is asked for → projects, members and quota can be read; none can change them, and none is about keys, people or providers | test |
| E77 | boundary | 1,000 projects, 5,000 people, 1,000 members in one project → every list has pages and is found by name; a sign-in with 200 groups reads no list as a whole | test |
| E78 | positive | Atlas with VMs from before this feature is updated → they are in the project "Default"; a key that was `admin` deletes a VM for good and is refused an image; the administrator signs in and sets up the second factor; a local developer is refused | test |
| E79 | positive | Sign-ins, refused ones, and every change to providers, people, projects, members, quotas and keys → recorded with who, when, from where and the result, without any secret | test |
| E80 | negative | Another website makes the browser of somebody who is signed in send a change → refused | test |
| E81 | boundary | Two administrators change the same quota, or the same provider, at the same moment → the second is told that it has changed meanwhile and sees the new values | test |
| E82 | positive | Somebody who never did it sets up Google and Microsoft → gets through with only what the page says, and the screens look like those of *Run a VM* | person |
| E83 | negative | Somebody starts a sign-in as themselves and makes another person's browser open the last step → no session there; a code of one provider brought to the step of another → refused | test |
| E84 | boundary | Two answers for a person who was never seen arrive at the same moment → one person, both signed in as them, the invitation used once | test |
| E85 | boundary | A group is renamed or moved at the provider → the same access; another group with the same name → none | test |
| E86 | negative | `Raka`, `raka` and `raka ` are tried with wrong passwords → one count. One password tried on 60 accounts from one address → `rate_limited`, also when no account reached its own limit | test |
| E87 | boundary | An administrator corrects one value of a way to sign in and leaves the secret out → the old secret is used; a secret that is sent empty → refused | test |
| E88 | boundary | An invitation is cancelled, also in the moment in which the person signs in for the first time → they are in the project or not, and the page says the same; invited anew → 14 days from then | test |
| E89 | boundary | A blocked person is added to a project → the page says that they are blocked; unblocked → they are in it | test |
| E90 | boundary | A VM that does not fit the quota is made → no VM and no disk is left behind; the check costs the same with 10 and with 10,000 VMs in the project | test |
| E91 | boundary | `atlas vm list` by somebody in several projects who named none → refused with the names to choose from; in only one → that one | test |
| E92 | boundary | An Atlas administrator looks through a project for an hour and changes nothing → one record that they were there; a member who does the same → none | test |
| E93 | boundary | 5,000 people are signed in → their hourly checks are spread, never more than 10 at the same moment; after the provider was away they do not all come at once | test |

## Risks

| Risk | Answer |
|---|---|
| Access: who may not, and another tenant | E5, E6, E10, E15, E21, E22, E48, E54, E67, E68, E76, E83, E85 |
| Bad input: empty, too long, missing, null | E4, E7, E31, E32, E47, E49, E63, E66, E87 |
| Same moment: twice, or two people at once | E7, E20, E36, E44, E47, E52, E58, E81, E84, E88 |
| Data loss: erased, half done, not undoable | E13, E14, E38, E51, E55, E60, E61, E78 |
| Load: a tenant with 100,000 of these | E33, E75, E77, E86, E90, E93; a company has thousands of people, not 100,000, and every list has pages |

## Limits

- From the last click at the provider to the console: 2 seconds, without the time of the provider.
- A right that is taken away in Atlas ends within 2 seconds; one that is taken away at the provider within 1 hour.
- Checking who somebody is and what they may do adds at most 5 ms to a request.
- Before the slice of a provider is done, a person signs in with a real one: a Google Workspace, a Microsoft 365 and a
  Windows Server with Active Directory, each with an account that is then disabled. What a provider answers to the
  hourly check of a disabled account is not known for certain before that. If it does not say no, D13 comes back to the
  owner.

## Open questions

None.

## Slices

This spec is built after S1 to S21 of *Run a VM*. S1 to S3 need only S2 of it and can go beside the rest.

The largest risk comes first. Before S2 is done, somebody disables an account at a real Google Workspace and a real
Microsoft 365 and writes down what each answers to the question of D13; S12 is built on that answer. S13 does the same
with a Windows Server.

Some examples are rules for every change: E48, E54, E68, E72, E79 and E80. The slice that names one brings the rule
and its test, and a later slice that adds something it is about adds that to the test. Until S16, each slice already
records its own changes, and encrypts its own secrets from S1 on (D33).

Each slice brings its command and its MCP tool, as far as D27 and D34 allow them.

| Slice | What a user can do after it | Examples | Depends on |
|---|---|---|---|
| S1 | Set up the sign-in of the company, and somebody of the company gets in | E1 E2 E7 E8 E11 E15 E80 E83 E84 | run-a-vm S2 |
| S2 | Do that with Google Workspace and Microsoft 365, and be told what is wrong | E3 E4 E5 E6 | S1 |
| S3 | Sign in as local administrator with a second factor | E35 E36 E37 | run-a-vm S2 |
| S4 | Make a project for a division; its administrator finds it, and nobody else does | E46 E47 E48 E49 E50 E54 E63 E78 | S1 S3, run-a-vm S4 S10 S11 S14 S18 S19 S20 S21 |
| S5 | Add and invite people to a project, and take them out | E16 E17 E18 E19 E20 E21 E22 E45 E55 E88 | S2 S4 |
| S6 | Correct a way to sign in, switch it off, remove it | E9 E13 E14 E87 | S5 |
| S7 | See the quota of a project, change it, and be refused above it | E56 E57 E58 E62 E76 E81 E90 | S6 |
| S8 | Shut down a VM to make room, and stay on when the quota is lowered | E59 E60 E61 E64 | S7 |
| S9 | Delete a project that is empty | E51 E52 | S5 |
| S10 | Make an API key on a screen, and withdraw it | E65 E66 E67 E68 E70 E71 | S7 S9 |
| S11 | Sign in with `atlas login` | E73 E74 E75 E91 | S5 |
| S12 | See where one is signed in, and be signed out when the company account is gone | E40 E41 E43 E93 | S11 |
| S13 | Sign in with Active Directory or LDAP | E10 E12 E29 E30 E31 E32 E33 E34 E39 E72 E86 | S6 S12 |
| S14 | Give a group of the company a role | E23 E24 E25 E26 E27 E85 | S13 |
| S15 | Find a person, block them, and help one who lost the phone | E38 E42 E44 E69 E77 E89 | S10 S14 |
| S16 | See in a project what an Atlas administrator did there | E53 E79 E92 | S8 S15 |
| S17 | Give a group of Google a role | E28 | S14 |
| S18 | Polish: setting up a provider needs only what the page says | E82 | S16 S17 |
