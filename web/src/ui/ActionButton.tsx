import type { ComponentProps } from "react";
import { type Action, useOnce } from "../lib/once";
import { Button } from "./Button";

type Props<Data> = Pick<ComponentProps<typeof Button>, "children" | "icon" | "look"> & {
  /** The mutation it starts, which needs no input. Show its refusal with `ActionError`. */
  action: Action<void, Data>;
  onDone?: (data: Data) => void;
};

/** A button that changes something: it shows that it is busy, and a double click sends once. */
export function ActionButton<Data>({ action, onDone, ...look }: Props<Data>) {
  const send = useOnce(action);
  return <Button {...look} isBusy={action.isPending} onClick={() => send(undefined, onDone)} />;
}
