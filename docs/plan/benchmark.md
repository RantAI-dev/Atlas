# Atlas beside other platforms, feature by feature

Read on 30 December 2026 from the makers' own documentation, unless a source below says otherwise. It answers one
question: what do they have that our list lacks? What followed from it is in [coverage.tsv](coverage.tsv).

How to read it: **yes** and **no** are what the pages say. **partly** means with a limit, at an extra price, or
named without detail. **–** means not found in the pages we read; it does *not* mean the product lacks it. The last column
is the feature of the [product map](product-map.md), so a plan: nothing of Atlas is built yet.

## Virtual machines and everything around them

| Capability | Proxmox VE | VMware | Nutanix | XCP-ng + Xen Orchestra | Harvester | Atlas |
|---|---|---|---|---|---|---|
| Ready-made MCP server | – | planned as a preview | preview | yes, reads only until switched on | – | 1 |
| Put a VM to sleep and wake it | yes | yes | – | yes | – | later |
| Start order when the server starts | yes | yes | partly | yes | – | **12, was later** |
| Protect a VM against deletion | yes | – | – | yes | – | **11, new** |
| Notes on a VM | yes | – | – | – | – | **11, new** |
| Act on several VMs at once | yes | – | – | – | – | **11, new** |
| Templates and clones | yes | yes | yes | yes | yes | 11 |
| Snapshots | yes | yes | yes | yes | yes | 10 |
| Snapshots on a schedule | – | – | yes | yes | yes | **10, new** |
| Snapshot with the memory | yes | – | – | yes | – | **later, new** |
| Change CPU or memory while on | yes | partly | – | – | yes | later |
| Promise more memory than there is | yes | yes | yes | – | yes | **later, new** |
| Tie a VM to certain CPU cores | yes | – | – | – | yes | **later, new** |
| Limit on disk speed | yes | partly | – | – | – | 10 |
| Limit on network speed | yes | partly | partly | – | – | **3, new** |
| Secure Boot | yes | yes | – | yes | yes | **13, was later** |
| Virtual TPM | yes | yes | yes | yes | partly | **13, was later** |
| Whole GPU for a VM | yes | yes | – | yes | yes | 18 |
| One GPU shared by VMs | yes | yes | yes | no | yes | later |
| USB devices | yes | partly | – | yes | yes | later |
| Memory encrypted against the server itself | yes | yes | – | – | – | **later, new** |
| Import straight from vCenter or ESXi | yes | own platform | yes | yes | yes | later, see below |
| Scheduled backup | yes | partly | yes | yes | yes | 15 |
| Incremental and encrypted backup | yes | – | – | yes | – | 15 |
| Backup checked or tried by itself | yes | – | – | yes | – | 15 |
| Backup that nobody can change for a time | – | – | – | yes | – | **15, new** |
| Restore of a single file | yes | – | – | yes | – | later |
| Copies to another place | partly | yes | yes | yes | partly | 36 |
| Restart elsewhere | yes | yes | yes | yes | – | 25 |
| Live migration | yes | yes | yes | yes | yes | 27 |
| Automatic balancing | partly | yes | yes | yes | yes | 28 |
| Switch off servers that are not needed | – | yes | – | yes | – | **later, new** |
| Survive a failed disk with one server | yes | – | – | – | – | **4, new** |
| Encryption of disks | partly | partly | yes | – | yes | **4, was later** |
| Two network cables used as one | yes | – | – | – | yes | **4, new** |
| Private network over several servers | yes | yes | yes | yes | partly | **23, new** |
| Firewall rules for groups of VMs | yes | partly | yes | partly | – | 17 |
| Load balancer | – | partly | – | – | yes | 31 |
| LDAP or Active Directory | yes | – | yes | yes | – | 2 |
| SAML | – | – | yes | yes | – | later |
| Two-factor sign-in | yes | – | – | yes | – | **2, was later** |
| Quotas | – | partly | yes | yes | yes | 2 |
| Audit log | – | yes | yes | – | partly | 20 |
| Logs to a syslog server or SIEM | – | – | partly | yes | yes | **20, new** |
| Update without internet | – | – | – | – | yes | **22, new** |
| Update server by server | – | yes | yes | yes | yes | 33 |
| Kubernetes clusters as a product | – | yes | yes | yes | yes | no |
| Sandboxes for AI agents | – | announced | through NVIDIA's runtime | – | – | 6 |

## Sandboxes for AI agents

| Capability | E2B | Daytona | Modal | Vercel | CubeSandbox | Atlas |
|---|---|---|---|---|---|---|
| On your own servers | in your cloud account, by contract | your own servers can be attached | – | – | yes | the whole product |
| Commands and files | yes | yes | yes | yes | yes | 6 |
| Interactive terminal | yes | yes | – | partly | yes | **6, new** |
| Address for a port, closed with a token | yes | yes | yes | – | yes | **6, new** |
| Your own domain for those addresses | yes | – | yes | – | yes | **6, new** |
| Labels, and a list filtered by them | yes | partly | yes | yes | yes | **6, new** |
| Size chosen for each sandbox | partly | yes | yes | yes | yes | **6, new** |
| Limit on how many run at once | yes | yes | – | yes | – | **6, new** |
| SSH, for an editor on a laptop | yes | yes | – | – | – | **later, new** |
| Code with variables that stay, and charts | yes | yes | – | – | yes | **7, new** |
| Docker inside a sandbox | yes | yes | – | yes | – | **later, new** |
| Volumes shared by sandboxes | yes | yes | partly | yes | yes | 7 |
| S3 buckets as a folder | yes | yes | yes | yes | yes | **19, new** |
| Pause with memory | yes | VMs only | no pause; memory snapshot is alpha | no | yes | 8 |
| Wake on a request | yes | – | – | yes | yes | 8 |
| Fork a running sandbox | yes | VMs only | – | – | yes | 8 |
| Go back in place | – | – | – | yes | yes | 8 |
| Rules for outgoing traffic | yes | yes | yes | yes | yes | 9 |
| Secrets the sandbox cannot see | yes | yes | yes | yes | yes | 9 |
| Reach a private network | partner | yes | – | yes | yes | **9, new** |
| Webhooks | yes | yes | – | yes | yes | 21 |
| Ready sandboxes kept waiting | – | yes | – | – | starts from a snapshot instead | no |
| GPU | no | yes | yes | – | on its roadmap | **later, new** |
| Desktop for agents that use a screen | yes | yes | – | – | yes | later |
| Windows | no | yes | – | no | – | **no, new** |

## What it means

1. **Nothing in the 36 features is unusual or unneeded**, and no whole feature was missing. What was missing are parts
   of features. The map keeps its 36 lines; some of them now hold more.
2. **The largest hole was a failed disk in a single server.** Stage 1 is sold as "one server a company can really
   use", and the older [storage plan](05-storage.md) §9 says that what is on the disk is then lost unless it was backed
   up. Proxmox VE offers mirrored disks in its installer. It belongs in *Install*, because disks are divided there.
3. **"Later" was too late for three things.** Disk encryption is chosen when disks are divided, and adding it
   afterwards means installing again. Two-factor sign-in was put off because an OIDC provider has it, but a direct
   LDAP sign-in and the local administrator do not. Secure Boot and a virtual TPM are nearly standard, and Windows
   Server uses them for BitLocker and Credential Guard.
4. **An MCP server is not what sets Atlas apart**, and having a sandbox is not either, as this map said before.
   Xen Orchestra has an MCP server, Nutanix has one in preview, VMware has announced agent sandboxes, and Nutanix
   uses NVIDIA's runtime. What we found nowhere is the combination: VMs, sandboxes that work with the E2B SDK, and storage,
   on one server of your own and without Kubernetes. It is a lead that can shrink, so wave B stays early.
5. **Import from vCenter comes right after import from files.** Proxmox VE, Nutanix, Xen Orchestra and Harvester all
   have it. Files work for every old platform, so they stay first; the owner left the choice to this comparison on
   30 December 2026.
6. **The engine we take from CubeSandbox does not cover the whole E2B SDK.** Its own comparison lists what is missing or
   different: reading a sandbox's numbers, listing and stopping commands, and volumes. *Run a sandbox* must say which
   of these Atlas adds.

## Limits of this reading

- VMware and Nutanix are the weakest columns: their detailed manuals did not open for us. Parts come from product
  pages, release notes and tables of contents, and for Nutanix from the community-made Nutanix Bible.
- Long pages were partly read as a summary. A "yes" that decides something in a spec is read again in that spec.
- Price, speed and ease of use were not compared, and nothing was installed or tried.
- Not looked at: Hyper-V and Azure Local, OpenStack, OpenNebula, Scale Computing, Sangfor, OpenShift Virtualization.

## Sources

- **Proxmox**: [VMs](https://pve.proxmox.com/pve-docs/chapter-qm.html),
  [`qm`](https://pve.proxmox.com/pve-docs/qm.1.html), [VM settings](https://pve.proxmox.com/pve-docs/qm.conf.5.html),
  [console](https://pve.proxmox.com/pve-docs/chapter-pve-gui.html),
  [installer](https://pve.proxmox.com/pve-docs/chapter-pve-installation.html),
  [server](https://pve.proxmox.com/pve-docs/chapter-sysadmin.html),
  [networks](https://pve.proxmox.com/pve-docs/chapter-pvesdn.html),
  [firewall](https://pve.proxmox.com/pve-docs/chapter-pve-firewall.html),
  [users](https://pve.proxmox.com/pve-docs/chapter-pveum.html),
  [HA](https://pve.proxmox.com/pve-docs/chapter-ha-manager.html),
  [replication](https://pve.proxmox.com/pve-docs/chapter-pvesr.html),
  [backup](https://pve.proxmox.com/pve-docs/chapter-vzdump.html),
  [Backup Server](https://pbs.proxmox.com/docs/introduction.html)
- **VMware**: [vSphere 9.1 FAQ](https://www.vmware.com/docs/vsphere-9-1-faq),
  [VCF FAQ](https://www.vmware.com/docs/vmware-cloud-foundation-9-0-general-faqs),
  [vSphere in VCF 9.0](https://blogs.vmware.com/cloud-foundation/2025/06/23/vsphere-in-vcf-9-0-whats-new/),
  [managing VMs, 8.0](https://techdocs.broadcom.com/us/en/vmware-cis/vsphere/vsphere/8-0/vsphere-virtual-machine-administration/managing-virtual-machines.html),
  [resources, 8.0](https://techdocs.broadcom.com/us/en/vmware-cis/vsphere/vsphere/8-0/vsphere-resource-management.html);
  press: [agent sandboxes](https://www.techtarget.com/it-infrastructure/news/366649184/VMware-wants-to-become-the-enterprise-home-for-AI-Agents),
  [MCP](https://www.networkworld.com/article/4218303/vmware-cloud-foundation-9-1-adds-transit-gateway-flexibility-segmentation-and-native-evpn-vxlan-support.html)
- **Nutanix**: [Prism](https://www.nutanix.com/library/datasheets/nutanix-prism),
  [AHV](https://www.nutanix.com/products/ahv), [Flow](https://www.nutanix.com/products/flow),
  [recovery](https://www.nutanix.com/products/nutanix-cloud-infrastructure/disaster-recovery),
  [MCP server](https://www.nutanix.com/blog/mcp-server-for-nutanix-api-is-now-available-in-technology-preview),
  [agents](https://www.nutanix.com/blog/scaling-autonomous-agents-nvidia-ai-q-openshell-nutanix-agentic-ai);
  community: [Nutanix Bible](https://www.nutanixbible.com/5a-book-of-ahv-architecture.html)
- **XCP-ng and Xen Orchestra**: [VMs](https://docs.xcp-ng.org/vms/vm-lifecycle/),
  [HA](https://docs.xcp-ng.org/management/ha/), [balancing](https://docs.xcp-ng.org/management/vm-load-balancing/),
  [devices](https://docs.xcp-ng.org/compute/), [networks](https://docs.xcp-ng.org/networking/),
  [quotas](https://docs.xcp-ng.org/management/cloud/),
  [backup](https://docs.xen-orchestra.com/backups-and-dr/backup-features-and-settings),
  [import](https://docs.xen-orchestra.com/migrate-from-vmware/v2v-migration-guide),
  [sign-in](https://docs.xen-orchestra.com/security/user-management/authentication-providers),
  [MCP server](https://docs.xen-orchestra.com/automation/mcp)
- **Harvester 1.9**: [VMs](https://docs.harvesterhci.io/v1.9/vm/index/),
  [backup](https://docs.harvesterhci.io/v1.9/vm/backup-restore/),
  [import](https://docs.harvesterhci.io/v1.9/advanced/addons/vmimport),
  [networks](https://docs.harvesterhci.io/v1.9/networking/harvester-network/),
  [load balancer](https://docs.harvesterhci.io/v1.9/networking/loadbalancer/),
  [logs](https://docs.harvesterhci.io/v1.9/logging/harvester-logging/),
  [quotas](https://docs.harvesterhci.io/v1.9/rancher/resource-quota/),
  [encryption](https://docs.harvesterhci.io/v1.9/volume/volume-security),
  [update](https://docs.harvesterhci.io/v1.9/upgrade/index)
- **Sandboxes**: [E2B](https://docs.e2b.dev/llms.txt), [Daytona](https://www.daytona.io/docs/llms.txt),
  [Modal](https://modal.com/docs/guide/sandboxes), [Vercel](https://vercel.com/docs/sandbox) and the pages under them;
  [CubeSandbox](https://github.com/TencentCloud/CubeSandbox) from the copy beside this repository
