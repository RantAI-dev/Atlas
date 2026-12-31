import { Plus } from "lucide-react";
import { formatCount, formatMemory } from "../../lib/format";
import { ButtonLink, type Column, Empty, Notice, PagedTable, RowLink, Screen } from "../../ui";
import { useVms, type Vm } from "./queries";
import { VmStatus } from "./VmStatus";

const columns: Column<Vm>[] = [
  {
    head: "Name",
    cell: (vm) => (
      <RowLink to="/vms/$id" params={{ id: vm.id }}>
        {vm.name}
      </RowLink>
    ),
  },
  { head: "State", cell: (vm) => <VmStatus vm={vm} /> },
  {
    head: "Size",
    from: "tablet",
    cell: (vm) => `${formatCount(vm.cpus, "CPU")}, ${formatMemory(vm.memoryMib)}`,
  },
  { head: "Disk", from: "tablet", cell: (vm) => `${vm.diskGib} GiB` },
  { head: "Started from", from: "desktop", cell: (vm) => vm.imageName },
  {
    head: "Made by",
    from: "desktop",
    cell: (vm) => <span className="text-muted">{vm.createdBy}</span>,
  },
];

export function VmsPage() {
  const vms = useVms();
  const create = (
    <ButtonLink to="/vms/create" look="primary" icon={Plus}>
      Create VM
    </ButtonLink>
  );
  const isEmpty = vms.rows?.length === 0;
  return (
    <Screen title="Virtual machines" actions={isEmpty ? undefined : create}>
      {vms.rows?.some((vm) => vm.state === "unknown") && (
        <Notice kind="unknown" title="The state of the VMs is not known right now">
          The part of Atlas that runs VMs does not answer. VMs that were on are probably still on.
        </Notice>
      )}
      <PagedTable
        what="The virtual machines"
        pages={vms}
        columns={columns}
        empty={
          <Empty title="No virtual machines yet" action={create}>
            Choose a Linux image and a size, and Atlas does the rest.
          </Empty>
        }
      />
    </Screen>
  );
}
