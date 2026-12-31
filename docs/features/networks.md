# Networks

A developer makes a private network for the parts of an application, and puts a VM on the network of the office when the
administrator allowed it.

- Where: Sidebar > Networks, and the tab "Network" of a VM. For Atlas administrators: Sidebar > All of Atlas > Company
  networks, with the tab "Cables"
- Shortcut: none
- Spec: docs/specs/networks.md
- Flow: none yet

## Before you start

- A server with KVM and two network sockets. The flow makes "the office" itself: a machine on the second socket with a
  VLAN that gives out addresses and one that does not.
- An Atlas administrator, and a developer and a viewer of one project.

## Must be true

- Two projects with the same range never meet (E3).
- A VM in a new private network reaches the internet and not the office (E14).
- A VM on a company network is reached from the office (E23); a project without the right does not see it (E25).
- A card added to a VM that is on works without a restart (E37).
- A cable change that nobody keeps is taken back, and the console answers again (E57).
- After the update from *Run a VM*, VMs are still on, with the same address (E64).

## Must be fast

- A new network or card: 2 seconds. Something closed: 2 seconds.

## States to capture

- Networks: filled, empty, a viewer's. One network: way out on and off, open to the office, delete refused.
- Company networks: empty, filled, new with each kind of address, nothing on the cable, right refused.
- Cards of a VM: filled, none, add, address taken, needs a restart, cable out.
- Cables: filled, waiting for "Keep", taken back.

## Traps

- None yet.
