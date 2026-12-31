# Brief: Terminal and guest agent

Product map: 12
Depends on: 1, 3

## Problem

From outside, a VM is a black box: its address, how full its disk is and whether its database is ready are not known.
And the picture of a screen cannot copy text.

## What it brings

- A text terminal in the browser, for VMs that offer a serial console.
- With a small program in the VM: its addresses, its real memory and disk use, a clean shutdown.
- Copies that are consistent: programs write everything out before a snapshot or a backup.
- A new password or SSH key for somebody who lost theirs.
- Start order: a VM waits until another one answers.

## Not in it

Running any command in a VM from the console. Watching the programs in it.

## Screens

"Terminal" beside "Screen"; what is known from inside on the page of the VM, and how to install the program when it is
missing; "Starts after" in its settings.

```
db-01   Running          [ Screen ] [ Terminal ]
Address     10.20.0.14, 10.20.0.15          from inside, 4 seconds ago
Memory      6.1 of 8 GiB used by programs
Disk /      71% full     /data   38% full
```

## How it is built

The agent that QEMU has had for years (`qemu-guest-agent`): it is in every Linux distribution and in the drivers for
Windows. The terminal goes the way of the screen in feature 1. What comes from inside a VM is data from a stranger: it
is limited, checked and marked.

## Risks, and what to try first

- The program can do more than we need, such as running commands. Atlas allows a short list and refuses the rest.
- Freezing the file systems for a copy can stop a database for long. There is a limit, after which the copy is made
  without it and says so.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 12.1 | The existing guest agent, or one of our own | The existing one. Nothing we need is missing in it | open |
| 12.2 | Is it in the ready-made images | Installed at the first start when there is internet, and it can be switched off | open |
| 12.3 | Who may set a new password | Developers of the project; it is written in the audit log | open |
