# Brief: Sandbox templates

Product map: 7
Depends on: 6

## Problem

Every agent needs its own tools. Installing them in each new sandbox takes minutes and needs the internet.

## What it brings

- A template from a container image: a name, versions, the log of the build, a way back to the version before.
- The template is started once and its memory kept, so that a sandbox begins with everything loaded.
- A template that comes with Atlas for running code: variables stay between runs, charts come back as pictures.
- Volumes: a folder that outlives a sandbox and can be used by the next one.
- MCP servers inside a sandbox, started with it.

## Not in it

Docker inside a sandbox (later; ask the engine's guest kernel first). A registry of our own. A bucket as a folder:
feature 19.

## Screens

Templates; one template with versions, builds and what uses it; the live log of a build; volumes.

```
data-science        version 7   used by 31 sandboxes          [ New version ]
Build 8   ● Installing packages   1 min 12 s
          Pull image ✓   Start ✓   Install …   Keep memory
```

## How it is built

[04](../plan/04-sandboxes.md) §4: pull by digest, unpack, start, wait until it is ready, keep disk and memory. A build
runs in a sandbox itself. Volumes and the "Code Interpreter" calls follow the E2B SDK.

## Risks, and what to try first

- What is in memory when it is kept is in every sandbox: a password in a template is a password for all. Builds take
  secrets apart from the image.
- After an update of Atlas a kept memory may not start any more. Templates are then built again, before the old go.
- Images of 10 GB. Measure the build, the disk used, and the first start with the disk cold.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 7.1 | May a project take images from any registry | From a list the administrator keeps: Docker Hub and the company's own at first | open |
| 7.2 | Who sees a template | The project. An administrator can offer one to all projects | open |
| 7.3 | Old versions | The last 5 are kept, and each that a sandbox still uses | open |
