# 06 — Networking

Two data planes, chosen for what each workload needs: **OVN/OVS** for tenant virtual networks and VM ports, and a **per-TAP eBPF** path for sandboxes. An L7 **egress proxy** controls what sandboxes may reach, and an **ingress proxy** routes traffic into sandboxes and Services.

## 1. Physical and host networking

| Network | Purpose | Requirement |
|---|---|---|
| Management | API, agent sessions, etcd, BMC reachability | Any; TLS everywhere. |
| Cluster / overlay | Geneve tunnels between hosts, node-to-node proxy hops, migration streams | ≥ 10 GbE recommended; MTU ≥ 1600 or jumbo so the overlay carries 1500-byte tenant frames. |
| Storage | DRBD replication, Ceph public/cluster | ≥ 10 GbE for `replicated` / `cluster` classes. |
| Provider (optional) | VLAN or flat networks bridged to the datacenter | Trunk ports as configured by the operator. |

Install preflight proposes NIC roles from link speed, carrier and reachability, and shows the proposal before applying ([11](11-appliance-install-upgrade.md) §2). One NIC can carry every role on a single node. Bonds and VLAN sub-interfaces are first-class in the host network model; host network configuration is generated (systemd-networkd) and applied with automatic rollback if the agent cannot re-establish its control-plane session within 60 s.

## 2. Tenant networks: OVN

OVN (https://www.ovn.org/) provides logical switches, routers, ACLs, NAT and load balancers on Open vSwitch with Geneve tunnels.

### 2.1 Mapping

| Atlas resource | OVN object |
|---|---|
| `VPC` | Logical router + a per-VPC address scope |
| `Subnet` | Logical switch attached to the VPC router; DHCPv4 options; optional IPv6 |
| `Port` (VM NIC, Service NIC, gateway endpoint) | Logical switch port with port security (MAC + IPs) |
| `SecurityGroup` | Port group + ACLs (stateful) |
| `Router` external gateway | Gateway chassis on ingress-role hosts with SNAT |
| `FloatingIP` | `dnat_and_snat` NAT entry |
| Internal load balancer (for multi-instance Services, NFS gateways) | OVN load balancer |
| Provider network | Localnet port on a bridge mapping |

### 2.2 Control

- The **`network` reconciler is the only writer** to the OVN northbound database. Atlas resources in etcd are the source of truth; the northbound DB is a derived projection that can be rebuilt from etcd. Every OVN row carries `external_ids:atlas-uid` and `atlas-generation`; rows without an Atlas marker are reported, never deleted.
- Northbound/southbound OVSDB servers and `ovn-northd` run on control nodes (1 instance on a single node; a 3-member Raft cluster when the control plane has 3 voters — on the witness, the OVSDB member runs too so the pair + witness shape keeps quorum).
- `ovn-controller` and `ovs-vswitchd` run on every host; the agent creates the OVS port for a VM's TAP with the logical port's `iface-id` before the VMM starts.
- IPAM (subnet addresses, floating IP pools, MACs) is Atlas's, with CAS allocators in etcd ([02](02-architecture.md) §4.3).

### 2.3 Defaults

A new VPC has: one router, no external gateway until requested, a default security group that allows egress and intra-group ingress only. Port security is always on; a port cannot send from an address it was not assigned.

### 2.4 Service endpoints inside a VPC

Platform services that tenants reach from inside a VPC (NFS shares, the metadata/egress gateway for VMs, private S3 endpoints) are attached as **logical ports backed by a host network namespace** per VPC, so that the service listens only on that tenant's network. This is how a `FileShare` is confined to its VPC ([05](05-storage.md) §2).

## 3. Sandbox networking: eBPF at the TAP

Sandboxes do not get an OVS port. Each sandbox has one TAP in its own network namespace peer, and three TC programs (reused from CubeVS; their source notices are inconsistent at the inspected revision and they are treated as GPL-2.0 kernel programs, built and loaded as separate objects — [03](03-atlas-vmm.md) §6) do forwarding, NAT, connection tracking and policy in the kernel: `from_cube` on each TAP's ingress (sandbox → host), `from_world` on the host NIC ingress, `from_envoy` on the host gateway device egress (proxy/host → sandbox).

### 3.1 Addressing

| Address | Value | Why |
|---|---|---|
| Guest-visible IP and gateway | Fixed link-local pair, identical in every sandbox | Restore and clone never re-address the guest; the template's memory image stays valid. |
| Host-side sandbox address | One address per sandbox from a **per-host, per-tenant block** (default /24 slices from a cluster sandbox range), allocated by the agent from a block the control plane leased to it | Stable identity for policy, audit, the egress proxy and intra-cluster routing. |
| SNAT address for internet egress | From the host's SNAT pool; deterministic per sandbox | External firewalls and logs see one source per sandbox. |

Per-host blocks are routed inside the cluster network: each host announces its blocks through the control plane (static routes installed by peers' agents; no routing protocol). Attaching a sandbox block to a tenant VPC — so sandboxes and VMs of the same tenant can talk privately — is done with a per-host transit port on the VPC's logical router and a static route for the host's tenant block; this lands with VPCs in M2.

IPv4 only for sandboxes in the first releases; IPv6 frames from a sandbox are dropped at the TAP so there is no unfiltered path.

### 3.2 Policy semantics (changed from upstream)

CubeVS evaluates "allow > deny > default-allow" and always denies the RFC 1918 and link-local ranges. Atlas changes the order to **reserved-deny first, then default-deny**. No permit — including a broad one — is evaluated before the unconditional exclusions:

1. **Anti-spoofing.** Source MAC and IP must be the sandbox's; anything else is dropped and counted.
2. **Reserved destinations, never permitted by tenant policy.** The host's own addresses, the management, cluster and storage networks, BMC ranges, other tenants' sandbox blocks and VPC ranges, metadata addresses, link-local other than the sandbox gateway, loopback, multicast and broadcast, and the operator's `reservedCidrs` list. Dropped and counted. This set is one LPM map owned by the platform, loaded before any tenant map.
3. **Sandbox gateway** → host services (DNS, metadata) only on their ports.
4. **Tenant VPC ranges** → allowed only if the sandbox's policy enables VPC access.
5. **Allow entries** (CIDR + optional port/protocol, or an address learned from an allowed domain) → allowed; entries flagged L7 are redirected to the egress proxy.
6. Everything else → dropped and counted.

`EgressPolicy.spec.internetAccess: open` is an explicit, auditable setting that installs "any destination that survived step 2"; it is never the default and it cannot reach a reserved range.

**Domain-based rules** use the upstream mechanism: the TAP program inspects DNS queries; replies for allowed names are handed to the agent, which inserts resolved addresses with the record's TTL and re-injects the reply. Three additions close the obvious holes:

- A resolved address inside a reserved range is **not inserted** (DNS rebinding to internal addresses), and step 2 would drop it anyway because it runs first on every packet.
- A learned address is an L3/L4 permit for **that address**, which may serve many names. Where the rule is an L7 rule, the address is only a route to the proxy; the proxy decides on the name (§4). Where the rule is L3/L4-only, the documentation says plainly that the permit is to the address, not the name.
- While the agent is down, DNS for policy-controlled names is blocked (fail closed) and already-learned addresses continue until their TTL.

### 3.3 Ordering and lifetime guarantees

**First start.** The sandbox's policy maps are fully populated, **then** the TC program is attached to the TAP, **then** the TAP is handed to the VMM, **then** vCPUs run. A sandbox can never transmit before its policy exists. The order is asserted by an integration test that starts a guest which transmits on its first instruction.

TAPs are pooled and addresses are recycled, so the guarantee has to hold for the whole life of the interface, not just its first use:

| Concern | Rule |
|---|---|
| Identity | Every map entry, NAT session and proxy connection is keyed by the sandbox's **immutable generation ID** (a 64-bit value unique for the life of the host), never by ifindex or address alone. The upstream programs key policy by ifindex; Atlas's patch series adds the generation to the per-TAP metadata and to every lookup. |
| Pooled state | A TAP in the pool is down and carries a **deny-all** generation. Assignment writes the new generation's maps completely, then flips the TAP's metadata to it in one map update, then brings the link up. |
| Partial installation | If any map write or hook attach fails, the TAP stays on deny-all and the create fails; there is no state in which some maps belong to the new sandbox and some to the old. |
| Hook presence | Programs are attached with kernel links (TCX links, which need Linux 6.6 or later — the appliance kernel is pinned above that: https://bpfconf.ebpf.io/bpfconf2024/bpfconf2024_material/tcx_netkit_update_and_global_sk_iter.pdf) and pinned, so they cannot be removed by an unrelated `tc` operation or disappear when the loader exits. The agent verifies on every create and every 10 s that each required hook (TAP ingress, host NIC ingress, gateway egress) holds the expected program ID; a missing hook on a TAP takes that TAP's link down and fails the sandbox, and a missing host-level hook marks the node unschedulable and alerts. |
| Policy replacement | New maps are built under a new policy revision and switched atomically; established L3/L4 sessions are re-evaluated against the new revision on their next packet. |
| Rollback, clone, restore | The generation changes, so pre-existing NAT sessions and proxy connections cannot match ([04](04-sandboxes.md) §5.4 restore barrier). |
| Teardown and reuse | On kill: link down, switch to deny-all, close the proxy's connections for that generation and wait for them to drain, delete the generation's map entries and sessions, and only then return the TAP and the address to the pool. An address is not reissued for 60 s. |
| Loader or agent restart | Maps and links are pinned in bpffs and survive; the agent re-adopts by generation. A loader upgrade replaces programs through the links atomically. |
| Queues | Sandbox TAPs are single-queue; multi-queue is not offered for sandboxes, so there is no per-queue attach to get wrong. |

### 3.4 Rust control library

`crates/atlas-net-bpf` replaces the Go library: loads and pins the programs (with `aya`: https://aya-rs.dev/, or `libbpf-rs` if loader parity requires it — decided in the M1 spike), manages maps, runs the session and DNS reapers, exports per-sandbox counters (packets, drops by reason, sessions, SNAT port pressure). Map capacity alarms fire at 80 %.

Changes to the eBPF programs are a patch series against the pinned upstream source; each patch has a BPF unit test using the upstream test pattern (`*_test.bpf.c`) and a contract test at the packet level.

## 4. L7 egress proxy (`atlas-egress`)

Per host, written in Rust on `hyper`, `rustls` and `tokio`.

### 4.1 What credential injection does and does not guarantee

Injection keeps a secret out of the sandbox's **request path**: the sandbox never holds the value and cannot send it anywhere. It cannot stop the *recipient* from revealing it. An upstream that echoes request headers in its response, logs them where the tenant can read, or redirects with the credential in a URL hands the secret to the sandbox, and no proxy can prevent that. The guarantee is therefore stated as:

> An injected credential is delivered only to an origin that was approved for that secret by someone with authority over the secret, over authenticated HTTPS, and is never disclosed to the sandbox **by Atlas**. The approved origin is a trusted recipient.

Two consequences shape the design. First, **who may choose the destination**: permission to *use* a secret must not include permission to decide where it goes. Second, the test for this feature is not "scan guest memory", which proves nothing; it is that the binding rules below hold under different principals.

| Element | Rule |
|---|---|
| Secret binding | A `Secret` carries its own `allowedOrigins` (scheme `https`, exact host or a single-label wildcard, port) and optionally allowed methods and path prefixes. It is set by a principal with `secret:bind` on that secret — typically not the sandbox author. An egress rule may inject a secret only into requests that match the secret's own binding; a rule that names another origin is rejected at policy write time and again at load time. |
| Use | A sandbox author needs `secret:use` to reference the secret in a rule. `secret:use` does not grant `secret:bind`. Cedar evaluates both ([08](08-api-sdk-auth-tenancy.md) §4.3). |
| Transport | Injection only on HTTPS that the proxy originates, after it has **verified the upstream certificate** for the approved host against the system roots (or a CA pinned on the secret). Never on plain HTTP, never on pass-through. |
| Redirects | The proxy does not follow redirects; a `3xx` is returned to the sandbox. A follow-up request to another origin is a new request and gets no injection unless that origin is itself bound. |
| Response handling | Response headers named on the secret (default: `set-cookie` is passed, `authorization`-style echoes are not special-cased) are passed through unchanged. Atlas does **not** claim to strip reflected secrets from bodies; an optional per-secret `redactInResponses` does a streaming exact-match replacement for fixed-value secrets as defence in depth, and is documented as best-effort. |

### 4.2 One decision per request

Every request — each HTTP/1.1 request and **each HTTP/2 stream** — is authorized on its own, over one canonical tuple:

`(sandbox generation, tenant, scheme, authority host, port, verified upstream identity, resolved address, method, path)`

| Hazard | Handling |
|---|---|
| SNI ≠ `Host` / `:authority` | Rejected with `421`. The canonical host is the HTTP authority; it must equal the SNI of the sandbox's TLS session and the name on the upstream certificate the proxy verified. |
| HTTP/2 connection reuse and coalescing (a client may reuse a connection for another origin the certificate covers: https://www.rfc-editor.org/rfc/rfc9113.html#section-9.1.1) | The proxy's leaf certificate names exactly one host, so a conforming client will not coalesce; a stream whose `:authority` differs from the connection's host is rejected with `421` regardless. |
| Upstream connection pools | Keyed by `(tenant, sandbox generation, authority, port, injected secret ID or none)`. A connection that carried an injected credential is never reused for another sandbox, another secret, or a request without injection. |
| Destination address | The proxy resolves the authority itself (it does not trust the address the sandbox dialled), refuses any result in a reserved range (§3.2 step 2, same list), and connects only to an address it resolved. The address the sandbox dialled is used only to find the flow. |
| DNS change between check and connect | The address is checked at connect time, on the socket that is used; a rebind after the check cannot move the connection. |
| IP-literal authorities, IPv4-mapped IPv6, decimal/octal/hex host forms | The authority is parsed once into a canonical form. IP literals are allowed only by an explicit CIDR rule, are subject to the reserved list, and never receive injection. Non-canonical numeric forms are rejected. |
| `CONNECT` and forward-proxy requests | Refused (`405`). The proxy is transparent only. |
| Upgrades | WebSocket is allowed after the opening request is authorized; other `Upgrade` targets and HTTP/2 extended CONNECT are refused. |
| Pass-through rules | Match on SNI only, with the reserved-range check on the dialled address; no method or path matching, no injection. The audit event records that content was not inspected. |
| Request smuggling | HTTP/1.1 requests with both `Content-Length` and `Transfer-Encoding`, or malformed framing, are rejected rather than normalized. |

### 4.3 Operation

| Function | Design |
|---|---|
| Interception | The TAP program marks flows whose allow entry is L7; marked flows are delivered to the proxy's transparent listeners (TPROXY). |
| Tenant awareness | The proxy identifies the sandbox by its **generation ID**, carried from the TAP program in the flow's mark and cross-checked against the host-side source address map; a connection whose generation is no longer current is reset. Rules of one tenant are never evaluated for another's connection. |
| TLS inspection | Leaf certificates are minted per host name from a **per-tenant CA**; the CA's public certificate is delivered to the sandbox at start through envd `/init`, not baked into shared templates. Hosts hold a tenant's CA key only while that tenant has sandboxes there. |
| Rules | First match wins; match on scheme, host, port, method, exact or prefix path; actions `allow`, `deny`, `allow + inject`, `pass-through`. No match → deny. |
| Protocols | HTTP/1.1, HTTP/2, WebSocket. Non-HTTP TCP is only possible through L3/L4 allow entries. |
| Audit | Every decision is an audit event: time, tenant, sandbox, canonical destination, resolved address, rule, action, bytes, whether a secret was used (by ID, never value). Events go to the tenant audit log ([09](09-observability-and-operations.md) §4). |
| Limits | Per-sandbox connection and rate limits; request header/body size caps; idle and total timeouts. |
| Failure | Proxy down → L7-marked flows fail closed. The proxy restarts independently of sandboxes. |

## 5. Ingress (`atlas-proxy`)

| Path | Routing |
|---|---|
| `https://<port>-<sandboxId>.<domain>` (E2B convention) and `https://<domain>/sandbox/<sandboxId>/<port>/…` | Lookup of sandbox → node in an in-memory table fed by an etcd watch; authorization (public port, or access token, or Cedar for user sessions); forward. |
| envd (`49983`) | Same path; the per-sandbox envd token is checked at the proxy **and** by envd. |
| Service routes | [07](07-gpu-and-model-serving-seam.md) §5. |
| VM console WebSocket | Handled by the API role, not the proxy ([03](03-atlas-vmm.md) §5.3). |

**Node-to-node hop.** The proxy instance that receives a request forwards it to the proxy on the sandbox's host over an mTLS HTTP/2 connection (host certificates), and that instance delivers it to the sandbox's host-side address locally. Sandbox addresses therefore never need to be reachable from outside their host for ingress, and every cross-host hop is authenticated.

**Auto-resume.** A request for a paused sandbox with `autoResume` asks the control plane to resume it; the client receives `503` with `Retry-After` until the route is live. Idle detection for auto-pause is node-local, driven by the proxy's and the TAP program's activity counters.

**TLS.** Wildcard certificate for the workload domain supplied by the operator or obtained by ACME DNS-01 (operator-provided DNS credentials); for air-gapped installs, an operator-supplied CA.

**Origins.** Tenant-controlled content must never share a browser origin with the console or the API, or with another tenant.

| Surface | Origin | Rule |
|---|---|---|
| Console and API | `console.<domain>`, `api.<domain>` (and `e2b.<domain>`) | Session cookie is host-only (`__Host-` prefix), `Secure`, `HttpOnly`, `SameSite=Lax`; never set for a parent domain. Strict CSP; no tenant content is ever served here. |
| Sandbox and Service routes | `<port>-<sandboxId>.<workload-domain>`, where the **workload domain is a separate registrable domain** (or at minimum a dedicated subdomain that the console domain is not a parent of), so cookies and `document.domain` tricks cannot reach the console. Each sandbox is its own origin. | The proxy strips any cookie for the console domain and never forwards the console session. |
| Custom route hostnames | Verified per tenant (DNS challenge) before a `Route` may use them; names under the console, API and workload domains are reserved. | One hostname belongs to one project. |
| Path-based fallback (`https://<fallback-host>/sandbox/<sandboxId>/<port>/…`) | For sites without wildcard DNS. **All sandboxes then share one origin.** It is served only from a dedicated fallback host that is not the console or API host, responses carry `Content-Security-Policy: sandbox` so that browsers treat each response as a unique opaque origin, cookies set by workloads are stripped, and the console labels the mode as reduced isolation. It is off by default. | — |

The console scopes its client cache and its open watches to the active project and clears both on project switch and on sign-out ([10](10-ui.md) §6). A browser test runs two hostile tenant applications and an operator session side by side and checks that neither application can read the session, call the API with it, or read the other's storage.

Errors on the E2B routes follow the upstream shapes (for example the response for a nonexistent sandbox or closed port).

## 6. Host firewall and isolation

- Hosts run a default-deny nftables input policy generated by Atlas: only management, cluster and storage ports from the corresponding networks. Workload traffic never traverses the host's input chain.
- Sandboxes cannot reach host addresses, other hosts' management addresses, BMC networks or the metadata service of other tenants (enforced in the TAP program, step 5 above, with a contract test per range).
- VM ports get OVN port security plus security groups. There is no path from a VM to the host stack except explicitly published service endpoints.

## 7. DNS and metadata

- Sandboxes resolve through a host-local resolver on the sandbox gateway address; it forwards to operator-configured upstreams and is the choke point for domain policy.
- VMs get DNS servers through OVN DHCP options; an optional per-VPC resolver provides names for VPC resources.
- A metadata endpoint for VMs (instance identity, user data, SSH keys) is served on a link-local address by a per-VPC namespace endpoint; identity documents are signed.

## 8. Failure behaviour

| Failure | Behaviour |
|---|---|
| Agent down | Existing sandbox flows continue (kernel data path). Domain-controlled DNS is blocked. No new sandboxes. |
| `atlas-egress` down | L7 flows fail closed; L3/L4-allowed flows continue. |
| `ovn-controller` down on a host | Existing OVS flows keep forwarding; changes do not apply; node condition degraded. |
| Northbound DB lost | Rebuilt from etcd by the `network` reconciler. |
| Tunnel partition between hosts | BFD marks tunnels down; workloads on each side keep local connectivity; no automatic fencing from data-plane loss alone ([02](02-architecture.md) §7). |
| SNAT port exhaustion on a sandbox | New flows dropped and counted; surfaced as a sandbox condition and metric. |

## 9. Verification

| Test | What it proves |
|---|---|
| First-packet test | A guest transmitting at its first instruction is subject to policy (§3.3). |
| Spoof matrix | Wrong source MAC/IP, VLAN tags, IPv6, ARP for other addresses — all dropped. |
| Cross-tenant matrix | From a sandbox and from a VM: every other tenant's block, host and management addresses are unreachable. |
| Policy conformance | Table-driven: rule set × destination → expected verdict, at packet level, against the pinned BPF objects. |
| Egress proxy: binding | A principal with `secret:use` but not `secret:bind` cannot make a secret reach an origin outside its binding — at policy write, at load, and by request tricks (SNI/Host mismatch, second `:authority` on an H2 connection, IP literal, redirect, `CONNECT`, DNS answer changed between check and connect, IPv4-mapped IPv6). One test per row of §4.2, for H1, H2 and WebSocket. |
| Egress proxy: disclosure | The injected value never appears in anything Atlas sends to the guest or logs. A reflecting upstream **does** return it; the test asserts that this is the documented behaviour and that `redactInResponses` removes a fixed-value secret from a streamed body. |
| TAP lifetime | Real packets observed during pool reuse, agent restart, loader upgrade, policy replacement, rollback and a deliberately removed hook (§3.3); no packet from generation *g* is ever evaluated under another generation's policy. |
| Browser origins | §5: two hostile tenant applications and an operator session in one browser. |
| OVN projection | Random sequences of Atlas network API calls; the northbound DB must equal the projection of etcd state after convergence, including after the northbound DB is wiped. |
| Scale | 1,000 sandboxes on one host: map occupancy, per-packet cost, create-time network setup within its latency budget ([04](04-sandboxes.md) §7). |
