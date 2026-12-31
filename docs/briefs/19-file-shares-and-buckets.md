# Brief: File shares and buckets

Product map: 19
Depends on: 2, 3, 9, 10

## Problem

Two VMs need the same files, an application wants S3, and an agent has to leave its results somewhere. Today each
division sets up its own server for it.

## What it brings

- An NFS share for a project, with a size limit, reachable only from the networks that are chosen.
- An S3 bucket with keys of its own, a size limit, and an address that usual tools work with.
- A bucket as a folder in a sandbox.

## Not in it

SMB (later). Copies on several servers: feature 24. Everything S3 can do: a table says what works, made by tests.

## Screens

Shares; buckets with their files, keys and use; the lines to copy for mounting and for the usual tools.

```
Bucket: reports            212 of 500 GiB        [ Keys ] [ Connect ]
2026/     1,204 files
q4.pdf    3.1 MiB   today 09:12                  [ Download ] [ Delete ]
```

## How it is built

[05](../plan/05-storage.md) §2 and §6: NFS from the Linux kernel, S3 from VersityGW over a file system, later Ceph
behind the same address. Each network sees only its own shares.

## Risks, and what to try first

- NFS believes the VM who somebody is. A share is safe because of who can reach it, not by its users; the page says
  so.
- What S3 calls work differs between VersityGW now and Ceph later. Promise only what works on both.
- Many small files. Measure with a million.
- Probably two specs.

## Decisions

| Id | To decide | Recommended | Answer |
|---|---|---|---|
| 19.1 | Shares or buckets first | Buckets. Agents and applications ask for S3 | open |
| 19.2 | Reachable from the office | Buckets if the administrator allows it; shares only from networks of the project | open |
| 19.3 | A deleted bucket or share | Can be recovered for 7 days, like a VM | open |
