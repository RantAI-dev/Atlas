# Run a VM

A person makes a Linux VM on the company's server, uses it through its screen, and can take a delete back for 7 days.

- Where: Sidebar > Virtual machines. New one: the "Create VM" button there. Images: Sidebar > Images
- Shortcut: none
- Spec: docs/specs/run-a-vm.md
- Flow: verify/run-a-vm.spec.ts

## Before you start

- A server with KVM (`/dev/kvm` exists) and Atlas running on it.
- An account or key for each role: `admin`, `developer`, `viewer`.
- One ready-made image and one small ISO on the server.

## Must be true

- A VM from an image goes to Running by itself, and its screen accepts the chosen user and password (E1, E4).
- An installer that is finished is not started again (E3).
- Shut down lets the system inside close; when it does not respond, nobody cuts the power by itself (E27, E28).
- After the server restarts, what was on is on and what was off is off (E36).
- The Usage page follows what the VM does, and shows a time without readings as such (E80, E81).
- Choosing a tag shows exactly the VMs that have it (E84).
- A deleted VM comes back with its disk (E42), and only an administrator can delete for good (E45).
- A viewer sees no screen and no button that changes something (E23, E56).

## Must be fast

- Create to Running: 15 seconds, with the image on the server.
- Screen to first picture: 2 seconds.

## States to capture

- List: empty with and without an image, loading, failed to load, filled with every state, 1,000 VMs, a viewer's.
- Create: empty, filled, wrong fields, name taken, no room, from an ISO.
- VM: Creating, Running, Shutting down, did not respond, Off, Paused, Unknown, stopped unexpectedly, could not be created.
- Usage: filled, one moment, off and not measured, just made, as a table, failed to load.
- Screen: connecting, connected, somebody else there, reconnecting, the VM went off, no permission.
- Deleted: filled, empty, recover with a taken name, delete for good.
- Images: empty, the list, downloading, uploading, checksum wrong, no internet, in use.

## Traps

- None yet.
