import { Status } from "../../ui";
import type { Vm } from "./queries";

const states = {
  creating: { kind: "busy", word: "Creating" },
  running: { kind: "on", word: "Running" },
  off: { kind: "off", word: "Off" },
  unknown: { kind: "unknown", word: "Unknown" },
} as const;

export function VmStatus({ vm }: { vm: Vm }) {
  const { kind, word } = states[vm.state];
  return <Status kind={kind}>{word}</Status>;
}
