# Brief: GPU for a VM

Product map: 18
Depends on: 1, 2, 4

## Problem

GPUs are the dearest part of the server, and somebody keeps a list on paper of who uses which.

## What it brings

- See the GPUs of the server: model, memory, who uses them, temperature, errors.
- Give one or several whole GPUs to a VM. Give them back when it is off or deleted.
- Count them in the quota of a project.

## Not in it

One GPU for several VMs (later). GPUs in sandboxes (later). A model engine: feature 32. Moving such a VM while it is
on.

## Screens

GPUs of the server; "GPU" in the form, with what is free; the GPU on the page of the VM.

```
GPUs                                   3 of 4 in use
0  NVIDIA L40S  48 GiB   train-02 (Research)     81 °C
1  NVIDIA L40S  48 GiB   free
3  NVIDIA L40S  48 GiB   Set aside: did not reset after use     [ Details ]
```

## How it is built

The device goes to the VM whole (VFIO). A GPU is taken in the same transaction as the place of the VM, so it never
belongs to two. Detail: [07](../plan/07-gpu-and-model-serving-seam.md) §2 and §3.

## Risks, and what to try first

- **What the last VM left in the GPU's memory.** Each model needs its own tested way to reset and wipe it; one without
  is not offered. When it fails, the GPU is set aside until the server was restarted.
- A reset can hit other devices behind the same bridge. They are given out together or not at all (07 §3.1).
- A GPU shares its group with other parts of the machine on many boards. The check of feature 4 says so before buying.
- We need the hardware. Without a GPU server for tests nothing here can be shown to work.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 18.1 | Which GPUs we vouch for | NVIDIA first, the two models that the first customers have | open |
| 18.2 | A VM that is off | Gives its GPU back, and may not start when none is free. It can be set to keep it | open |
| 18.3 | A test server with a GPU | Needed before the spec. Which one, and from when | open |
