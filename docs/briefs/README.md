# Briefs

One page for each feature on the [product map](../plan/product-map.md) that has no spec yet. A brief says which problem
the feature solves, what it brings and what not, roughly how the screens look, how we think it is built, what can go
wrong, and what the owner has to decide.

**Nothing is built from a brief.** It has no examples of "done", so two people would build two different things from it.
It is there so that everybody sees where Atlas is going, and what a feature needs from the ones before it.

## From a brief to a spec

1. Take the lowest number whose "Depends on" is built or being built: `scripts/product-map.sh list`.
2. Do what "what to try first" says, on a branch that is not merged. What it shows goes into the spec.
3. Load the `spec` skill and give it the brief. The interview starts from its decisions instead of from nothing.
4. The pull request with the spec removes the brief. The check fails while a feature has both.

Stay two or three specs ahead of the building, not more. The first slices of a feature change what we know about the
next one, and a spec that is old when it is built is worse than a brief.

## Decisions

`scripts/product-map.sh decisions` lists what is open, with our recommendation. The owner's answer goes in the last
column: `yes`, or what was decided instead. A decision that is still open when the spec is written is asked then.

## What can be built side by side

"Depends on" means that the other feature must be there first; everything else can go on at the same time. The first
points at which more people help:

| When this is there | These can start, each on its own |
|---|---|
| 1 Run a VM | 2 Sign in and projects. After it, 3 Networks and 20 Audit log and usage |
| 3 Networks | 4 Install, 12 Terminal and guest agent, 17 Firewall and a way in |
| 4 Install | 5 Monitoring and alerts, 6 Run a sandbox, 10 Disks and snapshots, 18 GPU for a VM |
| 6 Run a sandbox | 7 Sandbox templates, 9 What a sandbox may reach |
| 10 Disks and snapshots | 11 Templates and clones, 13 Windows Server (with 12), 15 Backup and restore (with 12), 16 External storage |
