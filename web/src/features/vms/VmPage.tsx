import { formatCount, formatMemory, formatMoment } from "../../lib/format";
import { Copy, Facts, Loaded, Notice, Screen } from "../../ui";
import { useVm } from "./queries";
import { VmStatus } from "./VmStatus";

export function VmPage({ id }: { id: string }) {
  const vm = useVm(id);
  return (
    <Screen
      title={vm.data?.name ?? "Virtual machine"}
      parent={{ to: "/vms", label: "Virtual machines" }}
      status={vm.data && <VmStatus vm={vm.data} />}
    >
      {vm.data?.state === "unknown" && (
        <Notice kind="unknown" title="The part of Atlas that runs VMs does not answer">
          If the VM was on, it probably still is. Its state comes back by itself.
        </Notice>
      )}
      <Loaded query={vm} what="The virtual machine">
        {(vm) => (
          <Facts
            of={[
              ["Size", `${formatCount(vm.cpus, "CPU")}, ${formatMemory(vm.memoryMib)} memory`],
              ["Disk", `${vm.diskGib} GiB`],
              ["Started from", vm.imageName],
              [
                "User name",
                <span key="user" className="font-mono text-note">
                  {vm.userName}
                </span>,
              ],
              ["Made by", `${vm.createdBy}, ${formatMoment(vm.createdAt)}`],
              ["Id", <Copy key="id" text={vm.id} what="the id" />],
            ]}
          />
        )}
      </Loaded>
    </Screen>
  );
}
