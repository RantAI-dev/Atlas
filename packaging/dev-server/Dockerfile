# A server to develop and test on: Debian 13 with systemd, QEMU and etcd. The programs are not in it;
# scripts/dev-server.sh mounts the ones that were just built.
FROM quay.io/coreos/etcd:v3.7.5@sha256:9d4c55d4ff7ba40f5571860249f505982eedbc35e8e652bc3e986d6e2cb09275 AS etcd

FROM debian:13-slim
RUN --mount=type=tmpfs,target=/var/lib/apt/lists apt-get update -q \
  && DEBIAN_FRONTEND=noninteractive apt-get install -yq --no-install-recommends \
    systemd systemd-sysv dbus polkitd qemu-system-x86 qemu-utils xorriso socat procps \
  && ln -s /opt/atlas/atlasd /opt/atlas/atlas-agent /usr/bin/
COPY --from=etcd /usr/local/bin/etcd /usr/local/bin/etcdctl /usr/local/bin/
COPY sysusers.d/atlas.conf /usr/lib/sysusers.d/
COPY tmpfiles.d/atlas.conf /usr/lib/tmpfiles.d/
COPY polkit/50-atlas.rules /etc/polkit-1/rules.d/
COPY systemd/ dev-server/etcd.service /etc/systemd/system/
COPY dev-server/atlasd.env /etc/atlas/
RUN systemd-sysusers && systemd-tmpfiles --create /usr/lib/tmpfiles.d/atlas.conf \
  && systemctl enable etcd atlasd atlas-agent
STOPSIGNAL SIGRTMIN+3
CMD ["/sbin/init"]
