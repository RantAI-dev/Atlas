# Spec: Networks

Feature map: `docs/features/networks.md`

Product map: 3

## Problem and user

After *Run a VM* a VM can reach out, and nobody can reach it. A company server has to be on the network of the company,
so today it stays on the old platform. And the parts of an application, such as a database, need a network that other
divisions cannot see. With this feature a developer makes such a network alone, and an administrator decides once which
project may use which network of the office.

## Scope

- Private networks of a project: its own range, addresses given out by Atlas, a way out that can be switched off.
- Company networks: an Atlas administrator connects a VLAN of the office and names the projects that may use it.
- Several network cards for a VM, each on its own network: add, move and remove them while the VM is on.
- An address that stays with the VM, or one that somebody chose. A limit on the speed of a card.
- The cables of the server: what is plugged in, what each one is used for, and a change that takes itself back.
- What a private network may reach in the office: nothing, some addresses, or everything.

## Not in scope

The names in *italics* are features of the [product map](../plan/product-map.md).

- Rules for who reaches which port of a VM, publishing a port, an office address in front of a private VM:
  *Firewall and a way in*.
- A private network over several servers: *Several servers*. Two cables used as one: *Install*.
- IPv6. Every field and table can hold one later. Until then Atlas lets no IPv6 of a VM through.
- Connecting two private networks with each other, or one with another site (VPN).
- Networks for sandboxes: *What a sandbox may reach*.
- Changing the server's own address, its gateway or its names (DNS): *Install*.
- Giving a VM a whole trunk with several VLANs on one card.

## Decisions

Stated by the owner on 31 December 2026:

- D1. **Company networks belong to the Atlas administrator**, who connects a VLAN and names the projects that may use
  it. A project without the right does not see that the network exists.
- D2. **Developers make private networks themselves.** Two projects may use the same range.
- D3. **Who gives out addresses on a company network** is chosen for each: normally the office (its DHCP). Where the
  office has none, Atlas gives them from a range that the administrator names. Never both.
- D4. **Every project has a private network `default`** with a way to the internet. A new VM goes there unless somebody
  chooses another.
- D5. **From a private network the internet can be reached and the company network cannot**, except what an Atlas
  administrator allows. A VM that was broken into must not reach the computers of the office. This is stricter than
  D15 of *Run a VM*, and we found no other product whose documentation says that it does this from the start.
- D6. **The network with the VMs from before this feature** keeps its way to the company network until an Atlas
  administrator closes it, so that nothing breaks with the update.
- D7. **Cables are set up in the console** by an Atlas administrator. One cable may carry Atlas itself and the
  networks of VMs. A change that nobody confirms within 60 seconds is taken back. vSphere takes such a change back by
  itself too ([vSphere][1]), and 60 seconds is what nmstate waits ([nmstate][2]).
- D8. **Cards change while the VM is on**, as in Proxmox, where it is on from the start ([Proxmox][3]). At most 8 for
  each VM.
- D9. **An address stays with its VM** as long as the VM exists, also after it was deleted and recovered. Somebody may
  choose it. Where the office gives out addresses, the office decides; Atlas shows the card's MAC for that.
- D10. **What is in use is not taken away.** Deleting a network, or taking a project's right to a company network, is
  refused while a VM uses it, also a deleted one that can be recovered. The answer names the VMs. OpenStack refuses the
  second one too ([OpenStack][4]).
- D11. **There is no speed limit** until somebody sets one. An Atlas administrator can set the highest speed of a card
  for a project; a developer can set a lower one for a card.
- D12. **At most 100 private networks in a project**, as in OpenStack ([OpenStack][5]). An Atlas administrator can
  change the number.

Decided earlier: OVN and Open vSwitch from the first server on
([ADR-0008](../plan/adr/0008-networking-ovn-and-ebpf.md), 31 December 2026).

Proposed. Merging this spec accepts them:

- D13. **What "the company network" is.** All private addresses (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`,
  `100.64.0.0/10`), every network that the server itself is in, and further ranges that the administrator adds, for a
  company that uses public addresses inside. Addresses that are for one cable only, for groups or reserved
  (`169.254.0.0/16`, `224.0.0.0/4`, `240.0.0.0/4`, `0.0.0.0/8`) are closed always. Everything else is the internet.
  The rule is about where a packet goes, not about a name, so a name of the internet that leads to an office address is
  closed too.
- D14. **The way to the company network belongs to one private network**: closed, some addresses, or open. An entry
  is one address or a range inside the company network, for everything or for ports of TCP or UDP; entries that overlap
  add up. Only an Atlas administrator changes it. The services of the server itself stay closed in all three, as E60 of
  *Run a VM* says, and its address cannot be an entry.
- D15. **The way out can be switched off** for a private network, by a developer. Then its VMs reach only each other,
  and no allowed address of the office either: open connections end, and names of the internet are not answered, because
  data can leave through those.
- D16. **The range of a private network** is one of D13's private ranges, from `/16` to `/28`. It must not overlap a
  network the server is in, nor another network of the same project. It cannot be changed later: a VM inside would not
  notice. The first address is the network's own; the last one is not used.
- D17. **The range of `default`** is `10.200.0.0/20`, room for about 4,000 VMs, the same in every project. An Atlas
  administrator can choose another for projects made from then on; Atlas proposes one when the server is in that range.
- D18. **Names inside a private network.** The name of a network follows the rule for a VM (D17 of *Run a VM*). A VM
  finds another by its name, `web-01`, or in full `web-01.app-private.internal`. `internal` is set aside for such use.
  Other networks do not get an answer.
- D19. **What a card may send.** Only from its own MAC. On a private network and where Atlas gives out addresses, only
  from its own address. Nowhere, also not on a company network, may a VM give out addresses. Where the office gives
  them out, a fixed address may be set inside the VM, as is usual in an office. Atlas then stops it from posing as the
  gateway that the office's DHCP names, or as another VM of Atlas. It cannot stop it from taking the address of some
  other computer, and the page says so.
- D20. **Atlas looks before it gives.** Before a company network with a range of Atlas is saved, Atlas asks on the
  cable whether somebody gives out addresses there. If so, it is refused. An address that something already answers on
  is left out and shown as taken by something else. Atlas asks about an address when it is about to give it, never about
  a whole range. A company network has a range of `/16` or smaller.
- D21. **What Atlas sees of a VLAN** is on its page: whether anything with that number arrives on the cable, and
  whether the office gives out addresses. If nothing arrives, it can be saved all the same, with a sentence for the
  office's network team, because the switch is the usual cause.
- D22. **An office without VLANs** connects its network without a number. On one cable each number can be connected
  once.
- D23. **A cable is known by the MAC of its socket**, not by a name such as `eno1` that can change. The page shows
  both, with speed and whether something is plugged in.
- D24. **A change to a cable is kept only when somebody presses "Keep"** in a console that works through the new
  setting. Only then is it written down for the next start of the server; so if the server or Atlas restarts before
  that, the old setting is back. Until then no other change is taken. A cable that carries only networks of VMs needs
  none of this.
- D25. **The first card is the main one.** It gives the way out. A further card on a network where Atlas gives out
  addresses gets an address without a way out, or a system with two ways out picks one by chance.
- D26. **Inside the VM.** A VM made from any of the ready-made images is set up so that every new card asks for its
  address by itself, and short names work. For any other system the page says what to do inside.
- D27. **A VM that has been on since before this feature** may have no free slot for another card. The page then says
  that it has to be shut down and started once. Moving the card it has works at once.
- D28. **An address that became free is given again last.** Otherwise a new VM gets the visitors of the old one.
- D29. **The size of a packet** in a private network is 1,442 bytes from the start, not 1,500. A network over several
  servers needs the difference, and changing it later would mean restarting every VM.
- D30. **The speed of a card** counts for each direction, 1 to 100,000 Mbit/s, and so does the highest speed of the
  project. What holds is the smaller of the two. A new maximum works at once, also for VMs that are on; the limit of the
  card is kept, and holds again when the maximum is raised.
- D31. **etcd says what should be, OVN is a copy.** Also which address belongs to which card is written in etcd first,
  never chosen by OVN. If its databases are lost, Atlas makes them again. What somebody added to OVN by hand is shown
  in the log and left alone. When `atlasd` is stopped, networks go on working.
- D32. **MCP and keys.** An API key of a developer can do in private networks and with cards what a developer can. No
  key touches cables, company networks, their projects or the way to the company network. MCP can see networks, make a
  private one, and add a card on a private network. It cannot put a VM on a company network, where everybody reaches
  it. It cannot remove or move a card, close a way out, or delete a network: each can cut off people.
- D33. **What changes in *Run a VM* and *Sign in and projects*.** D15 of *Run a VM* ends with this feature, and of its
  E78 the part about the office holds only for the network of D6. The quota of a project gets a fifth number, private
  networks (100 at the start, 0 means none), and the highest speed of a card (empty at the start: no maximum). A project
  that is deleted takes its private networks along.
- D34. **When cards can be changed:** while the VM is Running or Off. In any other state, and for a deleted VM, the
  answer is `conflict`. A VM has at most one card on one network.
- D35. **On a company network where the office gives out addresses**, only the MAC stays with the VM. An address cannot
  be chosen in Atlas, and a recovered VM may get another one.
- D36. **Asking twice.** Making a network and adding a card take the same key against doing it twice as making a VM
  (E16 of *Run a VM*). Opening and closing a way out says which of the two is wanted, so that a repeat changes nothing.
- D37. **What a project sees of a company network it may use:** name, number, who gives out addresses, how many are
  free when Atlas does, and its own VMs. Not the cable, the gateway, other projects, or what else has an address there.
- D38. **D10 holds for everybody**, Atlas administrators too. Rights are checked again at the moment the change is
  written, and a key goes on working when its maker has left, as D9 of *Sign in and projects* says.
- D39. **The network from before keeps its range**, whatever it is, as `default` of the project "Default". VMs keep
  their addresses. Connections to the outside that are open during the update may break once.

No new error code: `invalid_request`, `conflict`, `name_taken`, `quota_exceeded`, `permission_denied` and `not_found`
cover it.

[1]: https://techdocs.broadcom.com/us/en/vmware-cis/vsphere/vsphere/8-0/vsphere-networking/network-rollback-and-recovery/rollback.html
[2]: https://docs.rs/crate/nmstate/latest/source/query_apply/net_state.rs
[3]: https://pve.proxmox.com/pve-docs/qm.1.html
[4]: https://docs.openstack.org/neutron/latest/admin/config-rbac.html
[5]: https://docs.openstack.org/neutron/latest/configuration/neutron.html

## Who may do what

An Atlas administrator can do everything in every column. "-" is refused with `permission_denied`; a network that the
project may not use answers `not_found`.

| What | Viewer | Developer | Project administrator | API key |
|---|---|---|---|---|
| See the networks of the project, and the addresses in them | yes | yes | yes | yes |
| Make, rename or delete a private network; switch its way out | - | yes | yes | developer or higher |
| Add, move, remove or limit a card of a VM | - | yes | yes | developer or higher |
| Change what a private network reaches in the office | - | - | - | - |
| See the company networks that the project may use (D37) | yes | yes | yes | yes |
| Set up company networks and their projects, cables, highest speed, number of networks | - | - | - | - |

## Design

- Kind: new flow. The images below are approved by merging this spec. The names and numbers in them are made up.
- They are made with the parts and colours of the console (`web/DESIGN.md`) and those that *Sign in and projects* adds.
  Images ending in `-light` show the light theme and `-phone` a screen of 390 pixels wide. The page they were made
  from is thrown away; its code is not used.
- Loading, failed and "show more" look as in *Run a VM*.

**Networks of a project**

| Image | What it shows | Examples |
|---|---|---|
| [networks](networks/networks.webp), [light](networks/networks-light.webp), [phone](networks/networks-phone.webp) | Private networks and a company network | E1, E23 |
| [networks-empty](networks/networks-empty.webp) | None: `default` was deleted too | E11 |
| [networks-viewer](networks/networks-viewer.webp) | A viewer: nothing to press | E73 |
| [network-new](networks/network-new.webp) | Make a network | E1 |
| [network-new-wrong](networks/network-new-wrong.webp) | The name is taken, the range overlaps | E5, E6 |
| [network-too-many](networks/network-too-many.webp) | As many as the project may have | E7 |
| [network](networks/network.webp), [light](networks/network-light.webp), [phone](networks/network-phone.webp) | A private network and who is in it | E1, E9, E42 |
| [network-viewer](networks/network-viewer.webp) | The same for a viewer | E73 |
| [network-close](networks/network-close.webp) | Closing the way out | E8 |
| [network-closed](networks/network-closed.webp) | No way out | E8 |
| [network-delete-refused](networks/network-delete-refused.webp) | A VM uses it, also a deleted one | E9 |
| [network-delete](networks/network-delete.webp) | An empty one | E9 |
| [network-company](networks/network-company.webp) | A company network, as a developer sees it | E23, E75 |
| [quota-networks](networks/quota-networks.webp) | The number of networks and the highest speed, in the quota | E7, E53 |

**What a private network reaches in the office**

| Image | What it shows | Examples |
|---|---|---|
| [network-office](networks/network-office.webp) | Some addresses are allowed | E15 |
| [network-office-change](networks/network-office-change.webp) | Changing it, as an Atlas administrator | E15, E22 |
| [network-from-before](networks/network-from-before.webp) | The network from before this feature, open | E64, E65 |
| [company-ranges](networks/company-ranges.webp) | What counts as the company network | E20 |

**Network cards of a VM**

| Image | What it shows | Examples |
|---|---|---|
| [vm-create](networks/vm-create.webp) | Choosing the network in the form of a VM | E2, E42 |
| [vm-create-company](networks/vm-create-company.webp) | A company network, and what that means | E36 |
| [vm-network](networks/vm-network.webp), [light](networks/vm-network-light.webp), [phone](networks/vm-network-phone.webp) | The cards of a VM | E37, E45, E52 |
| [vm-network-viewer](networks/vm-network-viewer.webp) | The same for a viewer | E73 |
| [vm-network-none](networks/vm-network-none.webp) | No card | E40 |
| [vm-card-add](networks/vm-card-add.webp) | Add a card | E37, E42, E52 |
| [vm-network-added](networks/vm-network-added.webp) | Added, and what to do inside | E37 |
| [vm-card-address-taken](networks/vm-card-address-taken.webp) | The chosen address is in use | E43 |
| [vm-card-move](networks/vm-card-move.webp) | Move a card, and what it costs | E38 |
| [vm-card-remove](networks/vm-card-remove.webp) | Remove a card | E39 |
| [vm-card-restart-first](networks/vm-card-restart-first.webp) | No free slot | E41 |
| [vm-network-cable-out](networks/vm-network-cable-out.webp) | The cable of a network is out | E61 |

**Company networks**

| Image | What it shows | Examples |
|---|---|---|
| [company-networks](networks/company-networks.webp), [light](networks/company-networks-light.webp), [phone](networks/company-networks-phone.webp) | The list | E23, E29, E61 |
| [company-networks-empty](networks/company-networks-empty.webp) | None yet | E23 |
| [company-network-new](networks/company-network-new.webp), [phone](networks/company-network-new-phone.webp) | Connect one, the office gives out addresses | E23 |
| [company-network-new-range](networks/company-network-new-range.webp) | Atlas gives out addresses | E24 |
| [company-network-new-nothing](networks/company-network-new-nothing.webp) | Nothing arrives, with the sentence for the network team | E28, E79 |
| [company-network-new-two](networks/company-network-new-two.webp) | The office gives out addresses already | E26 |
| [company-network](networks/company-network.webp) | One company network | E23, E28 |
| [company-network-nothing](networks/company-network-nothing.webp) | Nothing arrives any more | E28 |
| [company-network-projects](networks/company-network-projects.webp) | A project still uses it | E30 |

**Cables**

| Image | What it shows | Examples |
|---|---|---|
| [cables](networks/cables.webp), [phone](networks/cables-phone.webp) | The sockets of the server | E55 |
| [cable-share](networks/cable-share.webp) | The cable of Atlas for VMs too | E56 |
| [cable-keep](networks/cable-keep.webp), [light](networks/cable-keep-light.webp), [phone](networks/cable-keep-phone.webp) | Waiting for "Keep" | E56, E57 |
| [cable-taken-back](networks/cable-taken-back.webp) | Taken back | E57 |
| [cable-in-use](networks/cable-in-use.webp) | A cable that networks use | E60 |

**The command**

| Image | What it shows | Examples |
|---|---|---|
| [command-line](networks/command-line.webp) | Make a network, add a card, list, a refused delete | E9, E71 |

## Examples of done

The owner stated the cases behind D1 to D12. The others are proposed; merging this spec accepts them. "The office" in
a test is a second machine on the same cable or VLAN, which the test makes itself.

**Private networks**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E1 | positive | A developer makes the network `app-private` with the range that the form proposes, and two VMs in it → both have an address of the range, reach each other and the internet, and a VM in `default` of the same project reaches neither | verify |
| E2 | positive | A project is made → it has the network `default`; a VM made without choosing a network is in it and reaches the internet | test |
| E3 | positive | Two projects have a network with the same range, and a VM with the same address in each → each reaches only its own; nothing of one arrives in the other, also no broadcast | test |
| E4 | boundary | A range of `/16` or `/28` → works; `/15`, `/29`, a public range, a range that is not aligned (`10.1.2.3/24`), empty → refused with the reason at the field | test |
| E5 | negative | The range overlaps a network the server is in, or another network of the project → refused, and it names which; the form proposes a free one | test |
| E6 | negative | The name is taken in this project, also at the same moment → `name_taken`; in another project the same name works | test |
| E7 | boundary | The project has 100 private networks → the next one is `quota_exceeded`; two at the same moment when there is room for one → one is made | test |
| E8 | positive | A developer switches the way out off → after a question that names the VMs, open connections to the outside end within 2 seconds, names of the internet get no answer, and the VMs still reach each other by name; switched on again → as before | verify |
| E9 | negative | A network is deleted that a VM uses, or a deleted VM that can still be recovered → `conflict`, and the page lists them; an empty one → gone, its name and range are free | test |
| E10 | boundary | A network is deleted while somebody makes a VM in it → one of the two is refused; there is never a card on a network that is gone | test |
| E11 | boundary | `default` is deleted, and it was the last one → the form of a VM asks for a network and offers to make one | test |
| E82 | negative | A name of a network has a capital, an underscore, a hyphen at the start or 64 characters, is empty or missing → refused at the field; 63 characters work | test |
| E83 | boundary | A network is renamed → names in it end in the new name, the old ones are not answered, open connections go on | test |
| E84 | boundary | "Make a network", or adding a card, is repeated after a timeout with the same key → one network, one card, the same answer; with other values → `conflict`; closing a way out twice → closed | test |
| E12 | positive | In a network, a VM asks for `web-01` and for `web-01.app-private.internal` → the address of that VM; after it is renamed the new name answers and the old one does not | test |
| E13 | negative | A VM asks for the name of a VM in another network or project → the same answer as for a name that does not exist | test |

**What a private network reaches**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E81 | boundary | The way out is closed and some addresses of the office are allowed → they give no answer either; opened again → they do | test |
| E14 | negative | A VM in a new private network connects to a computer of the office, to the office's gateway, or to another private address → no answer; the internet works | verify |
| E15 | positive | An Atlas administrator allows `10.0.5.12` with port 5432 for a network → its VMs reach exactly that port of that address within 2 seconds, and no other port or address; other networks do not | verify |
| E16 | negative | A name of the internet leads to an office address, or a VM reaches an office address through a redirect → no answer | test |
| E17 | negative | Opened for the whole company network → the services of the server itself and the networks of other projects still give no answer | test |
| E18 | boundary | An allowed address is taken away → an open connection to it ends within 2 seconds | test |
| E80 | negative | Only TCP port 5432 of an address is allowed → UDP on that port and a ping get no answer; an address like `169.254.169.254` never does | test |
| E19 | negative | A project administrator or an API key changes what the network reaches in the office → `permission_denied`; the page shows what is allowed and says who can change it | test |
| E20 | boundary | The administrator adds a public range as part of the company → it is closed for every private network from then on, except where it is allowed | test |
| E21 | negative | The office connects to a VM in a private network → no answer, whatever the network may reach | test |
| E22 | negative | An allowed address is not an address, is not in the company network, is everything (`0.0.0.0/0`), is the server's own, has a port of 0 or 65,536, or is written twice → refused at the field; 100 lines for one network work, 101 are refused | test |

**Company networks**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E23 | positive | An Atlas administrator connects VLAN 120 on a cable, with addresses from the office, and names the project Finance → a developer of Finance makes a VM in it; the VM has an address of the office, the page shows it, and a computer of the office reaches the VM | verify |
| E24 | positive | The same without DHCP in the office: the administrator names range, gateway, DNS and the part Atlas may give out → the VM gets an address of that part, and nothing outside it is ever given | verify |
| E25 | negative | A project without the right lists networks, or uses the id of VLAN 120 → not in the list, `not_found` | test |
| E26 | negative | Atlas is to give out addresses, and the office does that already on this VLAN → not saved, and the page says which address answered | test |
| E27 | boundary | An address of the part that Atlas gives out is used by a printer → that one is left out, shown as taken by something else, and the VM gets the next | test |
| E28 | boundary | Nothing with this number arrives on the cable → the page says so with a sentence for the network team; it can be saved, and shows by itself when something arrives | test |
| E29 | boundary | VLAN 1 and 4094, and no number → work; 0, 4095, text → refused; a number that is connected on this cable already → `conflict` that names the network | test |
| E30 | negative | The right of a project is taken away while one of its VMs uses the network, or a deleted one that can be recovered → `conflict`, and the page lists the VMs; when none does → gone from the project's list within 2 seconds | test |
| E31 | boundary | The right is taken away while a developer of that project makes a VM in it → one of the two is refused | test |
| E32 | negative | A company network that is in use is removed, or its cable or number is changed → refused with the projects and VMs that use it | test |
| E33 | boundary | The part that Atlas gives out is full → the VM is not made, and the message says that this network has no address left and who can make the part larger | test |
| E34 | boundary | The part is made smaller than what is in use → refused with the VMs outside it; made larger → at once | test |
| E35 | positive | A VM sends and receives on a company network → it sees only its own VLAN, also when it puts another number on its packets itself | test |
| E87 | negative | On a company network with addresses from the office, a VM gives out addresses, or answers for the gateway or for another VM of Atlas → nobody receives it | test |
| E88 | boundary | There, an address is chosen in Atlas → refused; a VM is recovered after its address went to something else → the same MAC, the page shows the address it has now | test |
| E89 | negative | A range larger than `/16`, a gateway outside the range, or a part to give out that is not inside it or holds the gateway → refused at the field | test |
| E36 | boundary | Somebody chooses a company network in the form of a VM → the form says that everybody in that network reaches every port of the VM | test |

**Cards of a VM**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E37 | positive | A developer adds a card on `app-private` to a VM that is on, made from each of the ready-made images → within 10 seconds the VM has the address that the page shows and finds `web-01` by its short name, without a restart, and its first card goes on working | verify |
| E38 | positive | A card is moved to another network while the VM is on → the same MAC, an address of the new network within 10 seconds, nothing of the old one arrives any more | verify |
| E39 | positive | A card is removed while the VM is on → after a question, the VM has no such card; the address is free | test |
| E40 | boundary | The eighth card → works; the ninth → refused. No card at all → works, and the page says that the VM has no network | test |
| E41 | boundary | The VM has been on since before this feature and has no free slot → adding says to shut it down and start it once; after that it works | test |
| E42 | positive | Somebody chooses the address `10.20.0.50` for a card → the VM has it, also after a restart of the VM, of the server, and after it was deleted and recovered | test |
| E43 | negative | The chosen address is in use, also by a deleted VM that can be recovered, is the network's own, the last one, or outside the range → refused at the field; two at the same moment → one | test |
| E44 | boundary | A VM is gone for good → its address is free, and new VMs get it only when no other is left | test |
| E45 | boundary | A VM has a card on two networks of Atlas → the way out goes through the first; both networks are reached | test |
| E46 | negative | A program in the VM sends from another MAC, from an address that is not the card's, or gives out addresses → nobody receives it; where the office gives out addresses, another address works and the page says that Atlas does not check it | test |
| E47 | negative | A VM sends IPv6, on any network → nothing leaves the card, and no address is given | test |
| E85 | negative | A card is added, moved, removed or limited while the VM is Creating, Shutting down, Paused, Unknown, deleted or could not be created → `conflict`, nothing has changed | test |
| E86 | negative | A second card on the same network, or nine cards when a VM is made → refused at the field | test |
| E48 | boundary | Two people change the cards of one VM at the same moment → the second is told that it changed and sees the new state | test |
| E49 | negative | A card is added and something fails half way → no card, no address and no part of it is left behind; the message says that nothing was changed | test |
| E50 | boundary | A VM is deleted, and one card was on a company network with addresses from the office → recovered with the same MAC | test |
| E51 | boundary | 100 VMs are made, started and deleted for good → no port in Open vSwitch or OVN and no address in use is left | test |

**Speed**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E52 | positive | A card is limited to 100 Mbit/s while the VM is on → within 10 seconds, over 20 seconds, 80 to 110 Mbit/s arrive in each direction; without the limit it is more | verify |
| E53 | boundary | The project may have 500 Mbit/s for a card and a developer sets 600 → refused with the number; an administrator lowers the project to 50 → every card of it, also of VMs that are on, has at most 50 | test |
| E90 | boundary | A card has a limit of 600, the project gets a maximum of 50 and later none → 50 holds, then 600; the limit left out of a request stays, sent as empty it goes; a maximum of 0 is refused | test |
| E54 | negative | A limit of 0, below 0, not whole or above 100,000 → refused; empty → no limit | test |

**Cables**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E55 | positive | An Atlas administrator opens the cables → every socket of the server with name, MAC, speed, whether something is plugged in, and what it is used for | verify |
| E56 | positive | The cable that Atlas itself uses is also given to VMs → the console goes on or comes back, asks "Keep this?", and after "Keep" it stays so, also after a restart of the server | verify |
| E57 | negative | The change cuts the console off, or nobody presses "Keep" for 60 seconds → the old setting is back within 10 seconds more, the console answers, and the page says that it was taken back and why | verify |
| E58 | boundary | The server loses power, or Atlas is restarted, before "Keep" → it starts with the old setting, and the console answers | verify |
| E59 | negative | Two administrators change a cable at the same moment, or one while another change waits for "Keep" → `conflict` | test |
| E60 | negative | A cable that networks use is taken away from VMs → refused with those networks | test |
| E61 | boundary | A cable is pulled out → within 10 seconds its page, its networks and the VMs in them say so; plugged in again → by itself as before | test |
| E62 | boundary | A socket is gone, because the card was replaced → its networks say that the socket is missing, and an administrator can give them another | test |
| E63 | boundary | After a restart the system names the sockets differently → every network is on the same socket as before | test |

**Going on, and going wrong**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E64 | positive | Atlas with VMs that are on is updated to this feature → they stay on, with the same address, in the network `default` of the project "Default"; they are without network for at most 10 seconds, connections between VMs go on, and they still reach the office; new networks do not | verify |
| E65 | positive | An Atlas administrator sees that `default` from before is open to the whole company network, and closes it → after a question that says how many VMs it is about | test |
| E66 | boundary | `atlasd` is stopped for 5 minutes → VMs go on reaching each other, the internet and the office; a VM that asks for its address again gets it | test |
| E67 | boundary | The databases of OVN are lost → within 60 seconds after the start every network is as before, with the same addresses | test |
| E68 | boundary | Somebody adds a switch to OVN by hand → it stays, and a line in the log names it; somebody changes one of Atlas → it is put right within 60 seconds | test |
| E69 | boundary | The part that sets up networks does not answer → a new VM or card says that this cannot be done now; nothing is shown as working that Atlas cannot see | test |
| E70 | positive | The server restarts → a VM has its network before it starts; it is never on a wrong one, also not for a moment | test |

**Everywhere**

| ID | Kind | Example | Checked by |
|---|---|---|---|
| E71 | positive | `atlas network create`, `atlas vm card add` and the MCP tools for the same → the same as from the console; `--output json` prints only JSON | verify |
| E72 | negative | A list of the MCP tools is asked for → networks can be read, one can be made and a card added; nothing removes or moves a card, closes a way out, deletes a network, or is about cables or company networks | test |
| E91 | negative | An AI agent makes a VM on a company network through MCP, or adds a card there → refused, with the page where a person can do it; on a private network → works | test |
| E92 | boundary | A developer is removed from the project while their change is under way → it is refused when it is written; a key they made goes on working | test |
| E93 | negative | An Atlas administrator deletes a network that is in use → `conflict`, as for everybody | test |
| E73 | negative | A viewer changes a network or a card → `permission_denied`; the console does not offer it | verify |
| E74 | negative | An id of a network of another project, for reading, in a new VM or as a card → `not_found`, as for one that never existed | test |
| E75 | negative | A developer or any API key sees or changes cables or company networks → `permission_denied`; a developer sees of a company network only what D37 names, and a search by address finds only VMs of the own project | test |
| E76 | positive | Every change to a network, a card, a right, a speed and a cable, also one that was refused or taken back → recorded with who, when and from where | test |
| E77 | boundary | 1,000 networks, 4,000 addresses in one network and 1,000 VMs → every list has pages and is found by name or address; a new card works as fast as with 10 | test |
| E78 | boundary | A project that is empty of VMs is deleted → its private networks go too, and its rights to company networks | test |
| E79 | positive | The office's network team gets only the page of a company network that shows nothing on the cable → knows what to change at the switch | person |

## Risks

| Risk | Answer |
|---|---|
| Access: who may not, and another tenant | E3, E13, E14, E17, E19, E21, E25, E35, E46, E47, E73, E74, E75, E80, E87, E91, E92, E93 |
| Bad input: empty, too long, missing, null | E4, E5, E22, E29, E43, E54, E82, E86, E89, E90 |
| Same moment: twice, or two people at once | E6, E7, E10, E31, E43, E48, E59, E84, E92 |
| Data loss: erased, half done, not undoable | E9, E30, E32, E49, E57, E58, E64, E67, E85, E88 |
| Load: a tenant with 100,000 of these | E77; a project has at most 100 networks, and one server at most about 1,000 VMs |

## Limits

- A new network or card is of use within 2 seconds, not counting what the system inside the VM needs.
- What is closed or taken away is closed within 2 seconds, also for connections that are open.
- Between two VMs on one server, and from a VM to the office on a cable of 10 Gbit/s, at least 9 Gbit/s with packets
  of the usual size, measured on the server that *Run a VM* was measured on. The number is a target, not measured yet.
- **Tried before the first slice is built, on a branch that is not merged:** moving VMs that are on from the simple
  network to OVN (D6, E64), a cable that carries Atlas and VLANs at once (D7, E56, E57), and the speed limit of OVN on
  private and on company networks (D11, E52), a new card in each ready-made image (D26, E37), and stopping a VM from
  posing as the office's gateway (D19, E87). What the trial shows goes into this spec. If VMs cannot be moved while
  they are on, D6 comes back to the owner.

## Open questions

None.

## Slices

This spec is built after *Sign in and projects*. S1, S2, S4 and S5 need only S4 of it, because they need more than one
project, and can go beside the rest.

The trials named under Limits come before S1. The largest risks are then built first: networks on OVN (S1), moving the
VMs that are on (S2), and the cable that carries Atlas itself (S5). S1 and S2 go out to servers together: a server with
only S1 would have its old VMs on the simple network and its new ones on OVN.

Some examples are rules for every change: E47, E69, E73, E74, E75, E76, E84, E85, E91 and E92. The slice that names one
brings the rule and its test, and a later slice that adds something it is about adds that to the test. What *Run a VM*
says about a VM that poses as another (its E61) holds from S1 on.

Each slice brings its command and its MCP tool, as far as D32 allows them, and records its own changes.

| Slice | What a user can do after it | Examples | Depends on |
|---|---|---|---|
| S1 | Make a VM in the network of its project, closed to other projects and to the office | E2 E3 E14 E16 E21 E47 E51 E70 | sign-in-and-projects S4 |
| S2 | Update a server whose VMs are on, and lose no network when a part of Atlas fails | E64 E66 E67 E68 E69 | S1 |
| S3 | Make a private network and put VMs in it | E1 E4 E5 E6 E7 E73 E74 E82 E84 | S2, sign-in-and-projects S16 S17 |
| S4 | See the cables of the server, and which one is pulled out | E55 E61 E63 | S2 |
| S5 | Use the cable of Atlas for VMs too, and get the old setting back when it goes wrong | E56 E57 E58 E59 E76 | S4 |
| S6 | Connect a VLAN of the office and give it to a project | E23 E25 E28 E29 E35 E36 E46 E75 E87 E91 | S3 S5 |
| S7 | Find VMs by name, also in a network whose way out is closed | E8 E12 E13 E83 | S3 |
| S8 | Decide what a private network reaches in the office | E15 E17 E18 E19 E20 E22 E65 E80 E81 | S7 |
| S9 | Delete a network that nobody uses | E9 E10 E11 E92 E93 | S3 |
| S10 | Add a card to a VM that is on | E37 E40 E41 E45 E49 E71 E72 E85 E86 | S7 |
| S11 | Move a card to another network, or remove it | E38 E39 E48 | S10 |
| S12 | Let Atlas give out addresses on a VLAN | E24 E26 E27 E33 E34 E89 | S6 |
| S13 | Take a company network away from a project, change it, or give it another socket | E30 E31 E32 E60 E62 E78 | S6 S9 |
| S14 | Choose the address of a card, keep it, and find a VM by it | E42 E43 E44 E50 E77 E88 | S6 S10 |
| S15 | Limit the speed of a card, and of every card in a project | E52 E53 E54 E90 | S6 S10 |
| S16 | Polish: the office's network team knows what to change from the page alone | E79 | S8 S11 S12 S13 S14 S15 |
