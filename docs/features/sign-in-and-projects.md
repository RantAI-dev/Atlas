# Sign in and projects

People sign in with the account of their company, work in the projects they belong to, and stay inside the quota.

- Where: the sign-in page. Sidebar > Project: Members, Quota, API keys. Sidebar > Atlas: Projects, People, Ways to sign
  in, for Atlas administrators. Own account: the name at the foot of the menu
- Shortcut: none
- Spec: docs/specs/sign-in-and-projects.md
- Flow: none yet

## Before you start

- A local administrator, made with the command on the server.
- The provider and the directory that the tests run themselves, each with a person for every role and one in no project.

## Must be true

- Somebody of the company gets in with one click, and somebody else does not (E1, E5).
- Without a project there is nothing to see and somebody to ask (E15).
- A project one is not in looks like one that does not exist (E48).
- What is taken away is gone within 2 seconds, or 1 hour when the provider takes it (E40, E42, E55).
- A VM over the quota is refused with the numbers, and nothing that runs is stopped (E57, E60).
- A key is shown once and can never hand out access (E65, E68).
- There is always a way in for an administrator (E38, E44).

## Must be fast

- From the last click at the provider to the console: 2 seconds.

## States to capture

- Sign-in: every way, one that does not work now, wrong account, blocked, no project.
- Second factor: set up, code, wrong code, recovery codes, a recovery code used.
- Ways to sign in: none yet, choose, each form, test failed, test worked, on, secret ends soon, switch off.
- Projects: the list, over the quota, without an administrator, make one, name taken, delete refused.
- Members: filled, only one, add a person, add a group, invited, invitation ended.
- Quota: normal, full, over, change it. A VM refused because of it.
- API keys: empty, filled, make one, shown once, maker has no access, ends soon, withdraw.
- People: the list, one person, blocked. Own account with sessions. `atlas login`: confirm, done, too old.

## Traps

- None yet.
