# Brief: Services and model files

Product map: 32
Depends on: 18, 19, 23, 24, 31

## Problem

The company has GPUs and wants its own language model on them. The engine for it exists; what is missing is a place
that gives it GPUs, brings 140 GB of weights to the right server and starts it again when it falls.

## What it brings

- A Service: a program from a container image, always on, with a number of copies, GPUs and an address.
- Model files: brought in once, checked, and kept close to the GPUs.
- New versions one copy after the other, and back.
- What an engine needs from outside: health, load and the state of each copy, in the API and as events.

## Not in it

**The model engine and its router: they exist and stay their own product.** Atlas is the place they run on. No
training jobs. No functions.

## Screens

Services; one with its copies, GPUs, address and logs; model files with where they are.

```
llm-chat          4 of 4 copies ready        8 GPUs        [ New version ]
Model             llama-70b · 140 GB · on 3 of 3 GPU servers
Address           https://llm-chat.ai.example.com
```

## How it is built

[ADR-0018](../plan/adr/0018-model-serving-seam.md) and [07](../plan/07-gpu-and-model-serving-seam.md): the four things
`Service`, `Route`, `ModelArtifact` and `GpuClaim` are the border between Atlas and the engine.

## Risks, and what to try first

- **Try the border with the real engine first.** Let its team run it on a VM with a GPU from feature 18, and write
  down every place where they needed more.
- Several GPUs that talk to each other are slower in a VM. Measure, before choosing between a VM and the server
  itself.
- Loading takes minutes. A new copy counts only when it answers.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 32.1 | Does a Service run in a VM or straight on the server | In a VM. Straight on the server only by an administrator, with signed images, on servers set aside for it, as in ADR-0018 | open |
| 32.2 | Who from the engine's team decides the border with us | A name is needed before the spec | open |
| 32.3 | More copies under load, by itself | Not by Atlas: the router decides, and Atlas gives it the way to ask | open |
