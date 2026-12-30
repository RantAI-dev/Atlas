# Spec: Run a VM

Feature map: `docs/features/run-a-vm.md`

Product map: 1

## Problem and user

A division needs a Linux server today. It asks the infrastructure team and waits, because somebody there has to
do it by hand. The infrastructure team, for its part, cannot see who made what, or what is safe to remove. With
this feature a person, a script or an AI agent makes a VM in minutes on the company's own server, and a mistake
can be taken back.

This is the first feature of Atlas. What it settles (states, errors, access, the three ways in) the others copy.

## Scope

- Add what a VM starts from: a ready-made Linux image from a list, or an uploaded ISO or disk image.
- Create a Linux VM: what it starts from, its size, and how to sign in to it.
- See all VMs and their state, find one by name or by tag, and open one to see its details and who did what to it.
- Open its screen in the browser, with keyboard and mouse.
- See how busy it is: CPU, memory, disk and network, now and over the last 7 days.
- Start, shut down, restart and power off.
- Change its name, tags, CPU, memory, CPU type, and whether it starts with the server. Take its ISO out.
- Delete it, get it back within 7 days, or let an administrator delete it for good.
- Do the same from the console, the `atlas` command and MCP, with the exceptions named under Decisions.

## Not in scope

The names in *italics* are features of the [product map](../plan/product-map.md).

- Accounts, OIDC, LDAP, projects, quotas, and a screen for API keys: *Sign in and projects*. Until then everything
  is in one built-in project, and accounts and keys are made with a command on the server.
- Choosing a network, and reaching a VM from the office network: *Networks*. Until then a VM can reach out and
  is used through its screen.
- A second disk, a bigger disk, snapshots: *Disks and snapshots*. Copying a VM: *Templates and clones*.
- A text console, and numbers from inside the VM, such as how full its disk is: *Terminal and guest agent*.
- *Windows Server*. VMDK, OVA, and VMs that exist elsewhere: *Import a VM*. *Backup and restore*.
- The numbers of the server itself, a dashboard, a warning when something fills up, and numbers older than 7 days:
  *Monitoring and alerts*.
- A GPU, more than one server, live migration, and restarting a VM that crashed.
- Making several VMs in one request, folders, rights for each tag, and running VMs inside a VM.
- Adding an image from any address on the internet: the server would fetch whatever a user names.

## Decisions

Stated by the owner on 30 December 2026:

- D1. A VM starts from a ready-made image or from an ISO.
- D2. A deleted VM can be recovered for 7 days. It is off and hidden meanwhile, and its disk still counts. An
  administrator may delete it for good sooner.
- D3. After the server restarts, each VM returns to its last state. A setting on the VM turns that off.
- D4. Everything is reachable from the console, the `atlas` command and MCP, through one API.
- D5. For sharing the server out, follow what other platforms do. The numbers in D6 are read from that.

Proposed, and accepted by the owner on 30 December 2026:

- D6. **Sharing out.** VMs that are on may use up to 4 virtual CPUs for each CPU thread of the server, the starting
  value of OpenStack. Memory is never promised twice, as in Nutanix unless it is switched on: VMs that are on, each
  with 256 MiB extra for QEMU, fit in the server's memory minus a reserve, the larger of 4 GiB and 10%. Every VM that
  may have a running program counts as on, so also one that is Creating, Paused or Unknown. "Free" is what a new VM
  can be given, so with the 256 MiB already taken off. Disk is never promised twice either: a VM that is off or
  deleted still holds its disk, and an image holds the size it unpacks to from the moment it is accepted, also while
  it is still arriving. The ratio and the reserve are settings on the server, without a screen.
- D7. **Last state.** A VM that was on when the server stopped comes back on, also after a power cut and also when it
  had not answered a Shut down. A VM stays off when somebody shut it down, when it shut itself down, or when it had
  crashed. The server's own shutdown changes nothing. A Paused VM counts as on. A VM that stayed off only because
  there was no room is tried again at the next restart of the server.
- D8. **Two ways to stop.** "Shut down" asks the system inside and waits. "Power off" cuts the power and can lose
  unsaved work, so it asks for a confirmation. Atlas never turns the first into the second by itself, except when the
  server itself is shutting down.
- D9. **Only a VM that is off can be deleted**, as in Proxmox and vSphere. It stops a wrong click, or an agent, from
  taking down something in use.
- D10. **A deleted VM gives its name back at once.** If the name is taken when it is recovered, Atlas asks for
  another.
- D11. **Signing in to a VM made from an image** is with a user name and a password, and an SSH key if wanted. The
  password is required in this feature, because the screen is the only way in and an SSH key does not work there.
  Atlas keeps only a hash of it and never shows it again. A user name is 1 to 32 characters, `a`–`z`, `0`–`9`, `_` and
  `-`, starts with a letter, and is not an account that Linux has already, such as `root`. A password is 8 to 128
  characters. An uploaded disk image keeps its own accounts, unless the administrator says at the upload that it sets
  itself up at the first start (cloud-init). For the first kind and for an ISO the form has no sign-in fields.
- D12. **Roles.** `viewer` sees VMs and images. `developer` also creates, changes, starts, stops, deletes and recovers
  VMs, and opens screens. `admin` also adds and removes images and deletes for good. A viewer gets no screen, because
  a screen is also a keyboard.
- D13. **What MCP does not offer:** delete for good, remove an image, power off and restart (unsaved work is lost),
  upload (a file does not fit in a tool call) and the screen. A person does those in the console: `vm_get` gives the
  address of the VM's page, and `image_list` that of the Images page. Everything else has a tool, also Continue
  (`vm_continue`), Try again (`vm_retry`) and Remove for a VM that could not be created (`vm_delete`).
- D14. **The list of ready-made images:** Debian 13, Ubuntu 24.04 LTS, Ubuntu 26.04 LTS, Rocky Linux 9. Each is
  downloaded from its publisher when an administrator adds it, and compared with the publisher's checksum. A server
  without internet uses the upload.
- D15. **The network until *Networks* is built:** one private network on the server, with addresses given out by
  Atlas. The VMs of the project reach each other. A VM can also open connections to the internet and to the office
  network, and is seen there as the server. Nothing outside can open a connection to a VM. A VM cannot use another
  VM's address or give out addresses.
- D16. **A crashed VM stays off and says so.** Starting it again by itself belongs to high availability, in stage 2.
- D17. **A name** is 1 to 63 characters: `a`–`z`, `0`–`9` and hyphens, with no hyphen first or last. It is also the
  host name inside a VM made from an image. It is unique among the VMs that are not deleted.
- D18. **Signing in to Atlas until *Sign in and projects* is built.** The console takes a local account and its
  password; the command and MCP take an API key. Both are made with a command on the server and have a role.
  Everything goes over HTTPS. A session ends after 12 hours, or at once by signing out.
- D19. **The record of who did what** is kept for 365 days, also when the VM is gone. Until there is a screen for it,
  an administrator reads the record of a VM that is gone with the command or the API.
- D20. **UEFI or BIOS** is chosen by Atlas: UEFI for an ISO and for a disk image with an EFI partition, otherwise
  BIOS.

Asked for by the owner on 30 December 2026 (graphs, tags, CPU type), with details that are proposed here. Merging this
spec accepts them:

- D21. **How busy a VM is** is measured by the server from outside, so nothing has to be installed in the VM. *CPU* is
  the time of the VM's virtual CPUs, as a percentage of all of them. *Memory* is the VM's own memory that is held on
  the server: never more than its size, and it seldom goes down again, which the page says. *Disk* is what the VM
  reads from and writes to its disk. *Network* is in and out as seen from inside the VM. One reading every 10 seconds,
  kept for 7 days and then dropped. A graph, its table and the API use the same intervals, each with the average of
  its readings: 10 seconds for the last hour, 5 minutes for 24 hours, 30 minutes for 7 days. The command, the API and
  MCP also give now, the average and the highest reading. A time before the VM was made is blank; a time that it was
  off, or that Atlas did not measure, is shaded and says which. When Atlas did not measure, it does not guess whether
  the VM was on. The readings of up to 1,000 VMs fit in 5 GiB, which is taken off the free disk from the start. They
  are not in the store that holds the state of the cluster, and are deleted with the VM when it is gone for good. This
  is more than the "short local history" of [ADR-0017](../plan/adr/0017-observability-and-audit.md): Atlas keeps these
  7 days itself.
- D22. **Tags** are for finding VMs. A VM has at most 10, each written like a name but of at most 32 characters.
  Whoever may change a VM may change its tags in every state in which it can do anything to the VM. Adding or removing
  one tag is done by the server, so that two people who each add one both succeed. The list can be narrowed to one
  tag. Tags give nobody any rights.
- D23. **The CPU type** has three values. *Standard* is the default and needs an Intel Westmere or AMD Opteron G4 or
  later (x86-64-v2 with AES), which is also the least that Atlas runs on. It is the default of [Proxmox
  VE](https://pve.proxmox.com/pve-docs/chapter-qm.html) too. *Newer* is x86-64-v3, for software that needs AVX2. *Same
  as this server* passes the server's CPU on: the fastest, and by the [QEMU
  documentation](https://www.qemu.org/docs/master/system/qemu-cpu-models.html) not safe to move to a server with
  another CPU while the VM is on. That page also says that the named types do not carry every protection against CPU
  flaws by themselves, so Atlas adds to Standard and Newer the ones that the server has, at each start of the VM. In a
  cluster of different servers that set has to be agreed first; *Live migration and maintenance* settles how. No type
  lets a VM run VMs.
- D24. **Mistakes that platforms of this kind are known to make** are examples here, so that they are tested from the
  first day: E89 to E92.
- D25. **Who approves the screens.** The owner, as an exception to the lean team's rule that the designer does, until
  there is a designer. What is lost is the second pair of eyes on a misread need: the agents that challenged this
  spec look for gaps, not for whether it is the right feature.

New error codes: `insufficient_capacity` (409, `details` say which resource, how much was asked and how much is
free) and `name_taken` (409).

## States of a VM

What can be done in each state. Looking at the VM, its activity and its usage is always possible, except that a
VM that could not be created has no usage, and a deleted VM is seen only in the list of deleted VMs. Anything else is refused with `conflict` and is not offered on the screen, also not
in the menu of a row in the list. One exception: Delete is shown for a VM that is Running, and then says that it must be off first.

| State | Means | Can be done | Leaves it by |
|---|---|---|---|
| Creating | Its disk is being made | Look | Running, or Could not be created after 5 minutes at most |
| Could not be created | It holds nothing | Try again, Remove | The person |
| Running | It is on | Screen, Shut down, Restart, Power off, change the name, the tags and "Start with the server", take the ISO out | The person, or the system inside |
| Shutting down | The system inside was asked to close | Screen, Power off, change the tags | Off, or Running after 120 seconds |
| Off | It uses no CPU or memory. If it crashed, it says "Stopped unexpectedly" and when | Start, change everything, Delete | The person, or the server starting |
| Paused | The server could not write to its disk | Continue, Power off, change the tags | The person |
| Unknown | The part of Atlas that runs VMs does not answer | Look | By itself, when it answers again |
| Deleted | Off and hidden, for 7 days | Recover; an administrator also deletes for good | The person, or the end of the 7 days |

## Design

- Kind: new flow. The images below are approved by merging this spec (D25). The numbers in them are made up.
- The look is the one of `docs/plan/10-ui.md`: dark first, light available. Images ending in `-light` show the light
  theme and `-phone` a screen of 390 pixels wide. They were made from a throwaway page; its code is not used.
- "Create VM" shows the command that does the same, and it follows the form. That is how a person learns the command.

**Sign in**

| Image | What it shows | Examples |
|---|---|---|
| [sign-in](run-a-vm/sign-in.webp), [light](run-a-vm/sign-in-light.webp), [phone](run-a-vm/sign-in-phone.webp) | Sign in | E75 |
| [sign-in-wrong](run-a-vm/sign-in-wrong.webp) | Wrong account or password | E75 |
| [sign-in-locked](run-a-vm/sign-in-locked.webp) | Ten wrong tries in a minute | E75 |
| [sign-in-again](run-a-vm/sign-in-again.webp) | The session has ended | E79 |

**The list**

| Image | What it shows | Examples |
|---|---|---|
| [list-empty-no-image](run-a-vm/list-empty-no-image.webp) | Nothing yet, and no image: an administrator | E6 |
| [list-empty-no-image-developer](run-a-vm/list-empty-no-image-developer.webp) | Nothing yet, and no image: a developer | E6 |
| [list-empty](run-a-vm/list-empty.webp), [phone](run-a-vm/list-empty-phone.webp) | Nothing yet | E6 |
| [list-loading](run-a-vm/list-loading.webp) | Loading | E7 |
| [list-failed](run-a-vm/list-failed.webp) | The list cannot be loaded | E7 |
| [list](run-a-vm/list.webp), [light](run-a-vm/list-light.webp), [phone](run-a-vm/list-phone.webp) | Every state at once | E1, E40, E62 |
| [created](run-a-vm/created.webp) | A new VM appears by itself | E1 |
| [list-menu](run-a-vm/list-menu.webp) | The menu of one row | E43, E71 |
| [list-too-many-changes](run-a-vm/list-too-many-changes.webp) | Too many changes in a minute | E65 |
| [list-no-match](run-a-vm/list-no-match.webp) | Nothing has that name | E64 |
| [list-tag-menu](run-a-vm/list-tag-menu.webp) | Choosing a tag | E84 |
| [list-tag](run-a-vm/list-tag.webp), [phone](run-a-vm/list-tag-phone.webp) | Only one tag | E84 |
| [list-many](run-a-vm/list-many.webp) | A thousand VMs | E64 |
| [list-viewer](run-a-vm/list-viewer.webp) | A viewer: nothing to press | E56 |
| [list-unknown](run-a-vm/list-unknown.webp) | The part that runs VMs does not answer | E63 |

**Create**

| Image | What it shows | Examples |
|---|---|---|
| [create](run-a-vm/create.webp), [light](run-a-vm/create-light.webp), [phone](run-a-vm/create-phone.webp) | The form | E1, E5 |
| [create-filled](run-a-vm/create-filled.webp) | Filled in | E1, E5 |
| [create-iso](run-a-vm/create-iso.webp) | From an ISO | E2, E69 |
| [create-own-disk](run-a-vm/create-own-disk.webp) | From an uploaded disk | E69, E73 |
| [create-wrong](run-a-vm/create-wrong.webp), [phone](run-a-vm/create-wrong-phone.webp) | Every wrong field at once | E8, E10, E20 |
| [create-name-taken](run-a-vm/create-name-taken.webp) | The name is taken | E9 |
| [create-no-memory](run-a-vm/create-no-memory.webp) | Not enough memory | E11, E17 |
| [create-no-cpu](run-a-vm/create-no-cpu.webp) | Not enough CPUs | E12, E13 |
| [create-no-disk](run-a-vm/create-no-disk.webp) | Not enough disk | E15, E67 |
| [create-cpu-type](run-a-vm/create-cpu-type.webp) | Choosing the CPU type | E86 |
| [create-cpu-type-old](run-a-vm/create-cpu-type-old.webp) | The server cannot give one of them | E87 |
| [create-busy](run-a-vm/create-busy.webp) | Clicked: a second click does nothing | E16 |

**One VM**

| Image | What it shows | Examples |
|---|---|---|
| [vm-creating](run-a-vm/vm-creating.webp) | Being made | E1, E68 |
| [vm-failed](run-a-vm/vm-failed.webp) | Could not be created | E18, E68 |
| [vm-running](run-a-vm/vm-running.webp), [light](run-a-vm/vm-running-light.webp), [phone](run-a-vm/vm-running-phone.webp) | Running | E4 |
| [vm-menu](run-a-vm/vm-menu.webp) | The rest of the actions | E29, E33 |
| [vm-shutting-down](run-a-vm/vm-shutting-down.webp) | Shutting down | E27, E70 |
| [vm-no-answer](run-a-vm/vm-no-answer.webp) | It did not shut down | E28 |
| [vm-off](run-a-vm/vm-off.webp) | Off | E27, E30 |
| [vm-crashed](run-a-vm/vm-crashed.webp) | It crashed | E40, E72 |
| [vm-paused](run-a-vm/vm-paused.webp) | The server could not write to its disk | E62 |
| [vm-unknown](run-a-vm/vm-unknown.webp) | State not known | E63 |
| [vm-no-room](run-a-vm/vm-no-room.webp) | No room to start again | E14, E38 |
| [vm-iso](run-a-vm/vm-iso.webp) | The ISO is still in | E3 |
| [vm-edit](run-a-vm/vm-edit.webp) | Edit, while it is off | E33, E36 |
| [vm-edit-running](run-a-vm/vm-edit-running.webp) | Edit, while it is on | E33, E34 |
| [vm-edit-conflict](run-a-vm/vm-edit-conflict.webp) | Somebody else changed it meanwhile | E35 |
| [vm-power-off](run-a-vm/vm-power-off.webp), [phone](run-a-vm/vm-power-off-phone.webp) | Power off asks first | E29 |
| [vm-restart](run-a-vm/vm-restart.webp) | Restart asks first | E29 |
| [vm-delete](run-a-vm/vm-delete.webp), [light](run-a-vm/vm-delete-light.webp) | Delete | E41 |
| [vm-delete-running](run-a-vm/vm-delete-running.webp) | Delete is refused while it is on | E43 |
| [vm-deleted](run-a-vm/vm-deleted.webp) | Deleted, with a way back | E41 |
| [vm-usage](run-a-vm/vm-usage.webp), [light](run-a-vm/vm-usage-light.webp), [phone](run-a-vm/vm-usage-phone.webp) | How busy it is | E80, E82 |
| [vm-usage-moment](run-a-vm/vm-usage-moment.webp) | One moment, in all four graphs | E80 |
| [vm-usage-gaps](run-a-vm/vm-usage-gaps.webp), [phone](run-a-vm/vm-usage-gaps-phone.webp) | It was off, and Atlas was not measuring | E81 |
| [vm-usage-off](run-a-vm/vm-usage-off.webp) | It is off now | E81 |
| [vm-usage-new](run-a-vm/vm-usage-new.webp) | Just made | E81 |
| [vm-usage-table](run-a-vm/vm-usage-table.webp) | The same as a table | E80 |
| [vm-usage-failed](run-a-vm/vm-usage-failed.webp) | The numbers cannot be loaded | E93 |
| [vm-activity](run-a-vm/vm-activity.webp) | Who did what | E59, E77 |
| [vm-viewer](run-a-vm/vm-viewer.webp) | A viewer: no screen, no actions | E23, E56 |
| [vm-not-found](run-a-vm/vm-not-found.webp) | It does not exist, or is not yours | E57 |

**Screen**

| Image | What it shows | Examples |
|---|---|---|
| [screen-connecting](run-a-vm/screen-connecting.webp) | Connecting | E22 |
| [screen](run-a-vm/screen.webp), [light](run-a-vm/screen-light.webp), [phone](run-a-vm/screen-phone.webp) | Connected | E4, E22 |
| [screen-installer](run-a-vm/screen-installer.webp) | An installer | E2 |
| [screen-two](run-a-vm/screen-two.webp) | Two people at once | E25 |
| [screen-reconnecting](run-a-vm/screen-reconnecting.webp) | The connection dropped | E26 |
| [screen-off](run-a-vm/screen-off.webp) | The VM went off meanwhile | E26, E30 |
| [screen-ended](run-a-vm/screen-ended.webp) | Access was taken away | E24 |

**Deleted**

| Image | What it shows | Examples |
|---|---|---|
| [deleted](run-a-vm/deleted.webp), [phone](run-a-vm/deleted-phone.webp) | Waiting, for a developer | E41, E45 |
| [deleted-admin](run-a-vm/deleted-admin.webp) | For an administrator | E45 |
| [deleted-empty](run-a-vm/deleted-empty.webp) | Nothing there | E41 |
| [deleted-recovered](run-a-vm/deleted-recovered.webp) | Recovered | E42 |
| [deleted-name-taken](run-a-vm/deleted-name-taken.webp) | The name was given to another VM | E47 |
| [deleted-for-good](run-a-vm/deleted-for-good.webp) | Delete for good | E45 |

**Images**

| Image | What it shows | Examples |
|---|---|---|
| [images](run-a-vm/images.webp), [light](run-a-vm/images-light.webp), [phone](run-a-vm/images-phone.webp) | The list | E49, E73 |
| [images-developer](run-a-vm/images-developer.webp) | For a developer | E56 |
| [image-add](run-a-vm/image-add.webp) | Add one | E49 |
| [image-no-internet](run-a-vm/image-no-internet.webp) | The server has no internet | E51 |
| [image-upload-details](run-a-vm/image-upload-details.webp) | What kind of file it is | E69, E73 |
| [image-downloading](run-a-vm/image-downloading.webp) | Downloading | E49 |
| [image-uploading](run-a-vm/image-uploading.webp) | Uploading | E52 |
| [image-upload-waiting](run-a-vm/image-upload-waiting.webp) | The connection dropped | E52 |
| [image-checksum](run-a-vm/image-checksum.webp) | The checksum is wrong | E50 |
| [image-wrong-file](run-a-vm/image-wrong-file.webp) | Not a disk | E53, E73 |
| [image-points-elsewhere](run-a-vm/image-points-elsewhere.webp) | A disk that points to another file | E53 |
| [image-too-large](run-a-vm/image-too-large.webp) | Too large | E54, E67 |
| [image-remove](run-a-vm/image-remove.webp) | Remove one | E55 |
| [image-no-room](run-a-vm/image-no-room.webp) | No room for the file | E54, E67 |
| [image-in-use](run-a-vm/image-in-use.webp) | Still in use | E55 |

**Command line and MCP**

| Image | What it shows | Examples |
|---|---|---|
| [command-line](run-a-vm/command-line.webp) | The command | E5, E27, E41 |
| [command-line-refused](run-a-vm/command-line-refused.webp) | The command, refused | E11, E43, E56 |
| [command-line-usage](run-a-vm/command-line-usage.webp) | How busy, and tags | E84, E94 |
| [mcp](run-a-vm/mcp.webp) | An AI agent | E5, E58, E59 |

## Examples of done

"Refused" always means that nothing changed. Unless a row says otherwise it holds for the console, the command and
MCP alike, because all three use the same API. The owner stated the cases in E1, E2, E5, E36, E41, E42
and E45, and accepted the others up to E79. E80 and up are proposals: merging this spec accepts them.

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E1 | positive | A developer picks Debian 13, 2 CPUs, 4 GiB, 20 GiB, a user name and a password, and creates `web-01` → the list shows it going from Creating to Running, without reloading | verify |
| E2 | positive | A VM is created from an ISO with an empty disk → it starts from the ISO, and its screen shows the installer | verify |
| E3 | positive | The installer finishes and the VM restarts with the ISO still in it → it starts from its disk, not from the installer | verify |
| E4 | positive | A VM made from an image is running → its screen accepts the chosen user name and password, its host name is the VM's name, and it has an address that the console also shows | verify |
| E5 | positive | `atlas vm create`, and the MCP tool, with the values of E1 → the same VM as from the console; `--output json` prints only JSON on stdout | verify |
| E6 | negative | No VM exists yet → the list says so and offers "Create VM"; with no image either, it says to add one first, and only to somebody who may | verify |
| E7 | negative | The VMs cannot be loaded → the page says so with a way to try again and the request id; it never looks like an empty list | verify |
| E8 | boundary | A name of 63 allowed characters → accepted; 64, empty, `Web 01`, `-web` or a name in another script → refused, with the rule beside the field | test |
| E9 | negative | Another VM that is not deleted has the name → refused with `name_taken`, and asked to choose another; the form keeps everything else that was typed | verify |
| E10 | boundary | 1 CPU, 512 MiB, or a disk exactly as big as the image → accepted; 0 CPUs, 511 MiB, 1 GiB less than the image, a negative number, a fraction or a missing field → refused, and every wrong field is named at once | test |
| E11 | boundary | The form says that N MiB is free → a VM of N MiB is accepted; N + 1 → refused with `insufficient_capacity`, saying how much is free | test |
| E12 | boundary | The VMs that are on use exactly 4 CPUs for each thread → the last one starts; one CPU more → refused, naming CPU | test |
| E13 | boundary | One VM asks for more CPUs than the server has threads → refused, also when the total would fit | test |
| E14 | boundary | A VM fits when created and is shut down, others take its memory, and it is started again → refused with `insufficient_capacity`; the VM stays off and unharmed | test |
| E15 | negative | The new disk does not fit in what is left, counting VMs that are off or deleted → refused, and it says how much deleted VMs hold | test |
| E67 | negative | An upload of 60 GiB has been accepted, and a VM then asks for space that the upload still needs → the VM is refused; two uploads that fit one by one but not together → the second is refused | test |
| E16 | negative | "Create VM" is clicked twice, or the command is repeated after a timeout with the same key → one VM; the same key with other values → `conflict` | test |
| E17 | negative | Two people create a VM at the same moment and there is memory for one → one VM runs, the other is refused; never both | test |
| E18 | negative | Making the VM fails half way → it shows "Could not be created" with the reason in plain words, holds no CPU, memory or disk, and can be tried again or removed at once | test |
| E19 | boundary | Atlas restarts while a VM is being made → within 2 minutes of its return the VM is running or "Could not be created"; never Creating for ever, and never two | test |
| E68 | negative | Making a VM takes longer than 5 minutes → "Could not be created", and it holds nothing | test |
| E20 | negative | A VM from an image has no password, a password of 7 characters, the user name `root` or `Web Admin`, or an SSH key that is not one → refused, beside the field; a password of 8 → accepted | test |
| E69 | boundary | The VM is made from an uploaded disk image that keeps its own accounts → the form has no sign-in fields and says why; sending them anyway → refused | test |
| E21 | negative | The password is looked for in the API, the logs, the activity list and the files on the server → it is nowhere; only its hash is stored | test |
| E22 | positive | A developer opens the screen of a running VM → the picture appears, typing works, and Ctrl+Alt+Del and paste can be sent from a menu | verify |
| E23 | negative | A screen is opened without signing in, by a viewer, or with a pass that was used once or is 30 seconds old → no picture | test |
| E24 | boundary | Somebody has a screen open and their access is taken away → the screen closes within 30 seconds | test |
| E25 | positive | Two people open the same screen → both see and control the same picture, and each sees that the other is there | verify |
| E26 | boundary | The connection drops with the screen open → it says so over the last picture and reconnects by itself; if the VM went off meanwhile, it says that and offers Start | verify |
| E27 | positive | Shut down → the system inside closes properly and the VM is Off; its CPU and memory are free for others | verify |
| E28 | boundary | The system inside has not shut down after 120 seconds → the VM is Running again, with a note that it did not respond and a Power off button | verify |
| E70 | positive | Power off while the VM is Shutting down → it is Off at once, without waiting for the 120 seconds | test |
| E29 | positive | Power off, and Restart, each after a confirmation that names the VM and says that unsaved work is lost → it is off, or starts again | verify |
| E30 | positive | Somebody shuts the system down from inside → the VM is Off, and stays off when the server restarts; a restart from inside keeps it Running | test |
| E31 | negative | Start on a VM that is on, or Shut down on one that is off → answered as already done, and nothing happens to the VM | test |
| E32 | negative | Two people act at the same moment, one Start and one Delete → exactly one wins, the other gets `conflict`; a deleted VM never runs | test |
| E71 | negative | An action that the table of states does not allow, for each state → `conflict`, and the screen does not offer it, except Delete as in E43 | test |
| E33 | positive | A new name is saved → the list shows it, and the host name inside does not change; new CPU or memory is saved on a VM that is off → it has them at its next start | test |
| E34 | negative | CPU or memory is changed on a VM that is on → refused, and it says to shut the VM down first | test |
| E35 | negative | Two people edit the same VM and both save → the second gets `conflict`, sees the newer values, and loses nothing they typed | test |
| E36 | positive | The server restarts, planned or by a power cut → VMs that were on start again, VMs that were off stay off, VMs with "Start with the server" off stay off | verify |
| E72 | boundary | A VM crashed, and the server restarts later → it stays Off; a VM did not answer Shut down, and the server restarts → it is on again | test |
| E37 | boundary | The server is told to shut down → each VM is asked to shut down first and has 120 seconds; what is still on is powered off | test |
| E38 | boundary | After a restart there is less memory than before → VMs start in the order they were created while they fit; the others stay off and say why, and are tried again at the next restart | test |
| E39 | positive | Atlas itself stops and starts again → VMs keep running, and their state is right within 30 seconds of its return | test |
| E40 | negative | The program that runs a VM crashes → the VM is Off within 10 seconds with "Stopped unexpectedly" and the time; it is not started again | test |
| E41 | positive | A VM that is off is deleted → it leaves the list and appears under Deleted with the day it will go; the message offers Undo | verify |
| E42 | positive | A deleted VM is recovered within 7 days → it is back, off, with the same disk, size and address | verify |
| E43 | negative | Delete on a VM that is on → refused; the dialog says that it is on and offers Shut down | verify |
| E44 | boundary | 7 × 24 hours after the delete → it is gone for good and its disk space is free; one second before, it can still be recovered; both at once → one wins, and nothing is half recovered | test |
| E45 | positive | An administrator deletes a deleted VM for good, after typing its name → it is gone at once and its space is free; a developer does not get the button, and the API answers `permission_denied` | verify |
| E46 | boundary | The server was off, or its clock jumped, when the 7 days ended → the VM stays recoverable for 24 hours more | test |
| E47 | negative | A deleted VM is recovered and its name is taken → Atlas asks for another name, and recovers it under that | verify |
| E48 | negative | A new VM gets space that a deleted VM used → its empty disk reads as zeros; nothing of the old VM can be found | test |
| E49 | positive | An administrator adds Ubuntu 26.04 from the list → progress is shown, and it can be chosen when it is ready | verify |
| E50 | negative | The download does not match the publisher's checksum → it is thrown away, and the page says so with a way to try again | test |
| E51 | negative | The server has no internet → adding from the list says so and offers the upload | verify |
| E52 | positive | An administrator uploads an ISO and the connection drops for a minute → it goes on where it was; when the page is closed, the upload has to start again, and the part that arrived is removed within 24 hours | verify |
| E53 | negative | An uploaded file is not an ISO, qcow2 or raw disk by its content, whatever its name → refused; a qcow2 that points to another file → refused, always | test |
| E73 | negative | A raw file without a partition table, or a disk that says it is larger than 16 TiB → refused; the list of images shows the size a disk unpacks to, and that is the smallest disk of a VM | test |
| E74 | positive | A disk image installed for BIOS, and one installed for UEFI → both start | verify |
| E54 | boundary | A file of exactly 64 GiB → accepted; 1 byte more, or more than the space left → refused before anything is sent | test |
| E55 | negative | An image is removed while a VM has it as its ISO → refused, naming the VMs; VMs made from a disk image do not need it any more | test |
| E56 | negative | No credentials, or a revoked key → `unauthenticated`; a viewer who changes something → `permission_denied`; the console does not show a viewer those buttons | test |
| E75 | negative | Ten wrong passwords for one account within a minute → more tries are refused for 15 minutes, with the same answer whether the account exists or not; a request without HTTPS → no page and no API, only the way to HTTPS | test |
| E79 | boundary | The session ends after 12 hours while somebody is filling in a form → they sign in again, are back at the same page, and what they typed is still there, except a password | verify |
| E57 | negative | An id of another project, or one that never existed → the same `not_found` | test |
| E58 | negative | A list of the MCP tools is asked for → none can delete for good, remove an image, power off or restart | test |
| E59 | positive | An AI agent creates a VM through MCP → the VM's activity shows the key's name, the time, "MCP" and the result; the same for the command, the console and the API, and for refused tries | verify |
| E76 | boundary | A VM is gone for good → an administrator can still read who made, used and deleted it, for 365 days; adding and removing images is recorded too | test |
| E77 | boundary | The same try is refused 10,000 times → the activity shows it as one line with a count, and opens as fast as before | test |
| E60 | negative | A program inside a VM connects to the server's own services, or to its internal addresses → no answer, except for addresses and names (DHCP, DNS) | test |
| E78 | negative | A VM uses the address of another VM, or answers requests for an address (DHCP) → nobody receives it; a VM connects to another VM of the project, or to an address in the office → it works; the office connects to a VM → no answer | test |
| E61 | boundary | One VM uses all its CPUs fully for 5 minutes → the console still answers within 1 second, and another VM still starts | verify |
| E62 | negative | The server cannot write to a VM's disk → the VM is Paused with the reason, and offers Continue and Power off; nothing it saved before is lost | test |
| E63 | boundary | The part of Atlas that runs VMs does not answer → states show as Unknown with the time last seen, and actions say that they cannot be done now; no VM is shown as Off that is on | test |
| E64 | boundary | 1,000 VMs, on and deleted together → the list opens within 1 second, 50 at a time, and finding a name searches all of them | test |
| E65 | negative | One caller makes more than 60 changes in a minute, refused ones included → `rate_limited`, with the seconds to wait; the console stays usable for others | test |
| E80 | positive | A program in a running VM uses all of its 2 CPUs for a minute → within 30 seconds the graph of the last hour is near 100%; pointing at a moment shows the values of that moment in all four graphs, and the table has the same intervals and numbers | verify |
| E81 | boundary | The VM was off, or Atlas was not measuring → that time is shaded and says which of the two it was, never a line at zero; the time before the VM was made is blank; only when the chosen time has no reading at all does the page say that the first numbers are on their way | verify |
| E82 | boundary | A reading is 7 days old → still there; older → gone; 1,000 VMs measured for 7 days → all of it is there in at most 5 GiB, and the page of one VM opens as fast as before | test |
| E83 | negative | Usage is asked for a VM of another project → `not_found`; a viewer of the project → sees the graphs | test |
| E84 | positive | Two of 1,000 VMs have the tag `shop`, and somebody chooses it → the list shows those two, wherever they were in the pages; the page's address keeps the choice; combined with a name both must fit | verify |
| E85 | boundary | 10 tags, or a tag of 32 characters → accepted; 11, 33, empty or `Pay Roll` → refused beside the field; the same tag twice → kept once; tags are changed while the VM is on → saved; two people add a different tag at the same moment → both are there, and the limit of 10 still holds | test |
| E86 | positive | A VM of each CPU type is made → inside, Standard has AES and no AVX2, Newer has AVX2, and Same as this server shows the server's CPU model; none of them can run a VM | test |
| E87 | negative | The server's CPU has no AVX2 → Newer cannot be chosen and says why; asking for it through the API → `invalid_request` | test |
| E88 | negative | The CPU type is changed while the VM is on → refused as in E34; while it is off → it has it at its next start | test |
| E95 | negative | A Standard or Newer VM starts → every CPU flag that protects against a CPU flaw, that the server has and that the pinned QEMU can pass on, is seen inside; Debian 13 inside lists no entry as "Vulnerable" for the lack of such a flag | test |
| E89 | positive | A VM of 20 GiB is made from a ready-made image of 3 GiB → the system inside has about 20 GiB at its first start, without anybody growing it | verify |
| E90 | boundary | Programs inside use all the memory of the VM → the system inside deals with it; the VM stays on, and so do the others | test |
| E91 | negative | 100 VMs are made, started and deleted for good → no process, network device or file of them is left on the server, and the used disk is back within 100 MiB, not counting the activity, the logs and the readings | test |
| E92 | positive | The same ISO is sent from the console, with the command, and through the API with its fields in another order → accepted each time | test |
| E93 | negative | The readings cannot be loaded → the Usage page says so, with a way to try again and the request id; the rest of the VM's page works | verify |
| E94 | positive | `atlas vm usage` and the MCP tool `vm_usage` are asked for the last hour → the same intervals and numbers as the graph in the console; the highest is that of the single readings; asked for 7 days → at most 400 intervals | verify |
| E66 | positive | The screens in both themes and on a small screen → they look like one product, and nothing on them has to be explained | person |

## Risks

| Risk | Answer |
|---|---|
| Access: who may not, and another tenant | E23, E24, E45, E56, E57, E58, E60, E75, E78, E83, E86, E95 |
| Bad input: empty, too long, missing, null | E8, E10, E20, E53, E54, E69, E73, E85, E87 |
| Same moment: twice, or two people at once | E16, E17, E32, E35, E44, E67 |
| Data loss: erased, half done, not undoable | E18, E19, E28, E72, E42, E44, E46, E48, E62, E90 |
| Load: a tenant with 100,000 of these | E64, E65, E77, E82, E84, E91; one server holds hundreds of VMs, not 100,000, and every list has pages |

## Limits

None of these is measured yet. They are targets; the first slice measures them on the build machine.

- From "Create VM" to Running, with the image already on the server: 15 seconds.
- From clicking Screen to the first picture: 2 seconds.
- A change of state is visible in the console within 2 seconds.
- The Usage page opens within 1 second, also for 7 days: no graph has more than 400 points.
- A VM: 1 CPU to the number of threads of the server, 512 MiB of memory and up, a disk of 1 GiB to 16 TiB.
- An uploaded file: 64 GiB.

## Open questions

None.

## Slices

Before S1 comes the code foundation: the layout of the code, the store, the checks. It changes nothing a user
sees, so it claims no example and is a pull request of its own.

The order settles the largest risks first: running QEMU (S1), its screen (S3) and closing its network (S4). From
S5 on, each slice also brings its command and its MCP tool, as D4 and D13 say. Until S12, the Debian image is
put on the server by the same kind of command that makes accounts (D18).

| Slice | What a user can do after it | Examples | Depends on |
|---|---|---|---|
| S1 | Sign in, make a Debian VM and see it reach Running; it outlives a restart of Atlas | E1 E21 E39 | - |
| S2 | Be let in, or refused, by role, by project and after wrong passwords | E56 E57 E75 E79 | S1 |
| S3 | Open the VM's screen and sign in to it | E4 E22 E23 E89 | S2 |
| S4 | A VM cannot reach the server, pose as another, or starve the rest | E60 E61 E78 E90 | S3 |
| S5 | Do the same with the `atlas` command and from an AI agent | E5 E58 E65 | S2 |
| S6 | See every mistake in the form at once, and never make a VM twice | E8 E9 E10 E16 E20 | S1 |
| S7 | Never promise more than the server has | E11 E12 E13 E17 | S6 |
| S8 | Shut down, start, restart and power off | E14 E27 E28 E29 E30 E31 E70 | S3 S7 |
| S9 | See what went wrong: not created, crashed, paused, unknown | E18 E19 E40 E62 E63 E68 | S8 |
| S10 | The server restarts and the VMs come back as they were | E36 E37 E38 E72 | S9 |
| S11 | Share a screen, lose the connection, lose the right to it | E24 E25 E26 | S8 |
| S12 | Add a ready-made image, and remove one | E49 E50 E51 E55 | S2 |
| S13 | Upload an ISO or a disk | E52 E53 E54 E67 E73 E92 | S5 S12 |
| S14 | Make a VM from an ISO or from an own disk | E2 E3 E69 E74 | S8 S13 |
| S15 | Delete a VM and get it back | E15 E32 E41 E42 E43 E47 E71 | S9 |
| S16 | A deleted VM goes for good, by hand or after 7 days | E44 E45 E46 E48 E91 | S15 |
| S17 | Change a VM's name, size and settings | E33 E34 E35 | S8 |
| S18 | Choose the CPU type | E86 E87 E88 E95 | S17 |
| S19 | Find a VM among a thousand, by name or by tag | E6 E7 E64 E84 E85 | S12 S17 |
| S20 | See how busy a VM is | E80 E81 E82 E83 E93 E94 | S5 S8 |
| S21 | See who did what, also when the VM is gone | E59 E76 E77 | S5 S16 |
| S22 | Polish: every screen looks and reads like one product | E66 | S4 S10 S11 S14 S18 S19 S20 S21 |
