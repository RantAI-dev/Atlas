# Brief: Templates and clones

Product map: 11
Depends on: 1, 10

## Problem

The tenth web server is set up by hand like the first, a little differently each time.

## What it brings

- Turn a VM into a template, with versions. Make a VM from it, as a full copy or one that shares the unchanged parts.
- Clone a VM. Make many VMs in one request, with numbered names.
- Own start-up data (cloud-init) for a VM or a template.
- Act on several VMs at once: start, shut down, tag, delete.
- Notes on a VM, and protection against deletion.

## Not in it

A catalogue of ready applications (later). Changing existing VMs when their template changes.

## Screens

Templates; "Create from template" in the form that exists; the list of VMs with a selection and one bar for it; the
result for each VM, also when some fail.

```
3 selected          [ Start ] [ Shut down ] [ Tags ] [ Delete ]            Clear
Shut down 3 VMs:   web-01 ✓   web-02 ✓   db-01 ✕ does not respond
```

## How it is built

On the copies of feature 10. An action on many is one request with a result for each, like the image of many copies in
the API of sandboxes ([04](../plan/04-sandboxes.md) §2.2).

## Risks, and what to try first

- A copy of a VM has the same host keys, machine id and passwords. cloud-init makes new host keys, but leaves the
  other two. So making a template cleans them from the copy, and Atlas warns where it cannot. Windows needs its own
  tool (feature 13).
- A shared copy keeps its template alive, and a template that looks deleted still uses disk.
- Half of 50 VMs fail for lack of room. Room for all is taken first, or none is made.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 11.1 | What a copy is, unless somebody chooses | A full copy. It depends on nothing and is easy to explain | open |
| 11.2 | How many VMs in one request | 50 | open |
| 11.3 | Who may take the protection off | Whoever may delete the VM. It guards against a mistake, not a person | open |
