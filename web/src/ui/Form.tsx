import {
  createContext,
  type FormEvent,
  type ReactNode,
  use,
  useEffect,
  useRef,
  useState,
} from "react";
import type { ApiError } from "../contracts/client";
import { Button } from "./Button";
import { Notice } from "./Notice";

type Send = { error: ApiError | null; isPending: boolean };

const Sending = createContext<Send>({ error: null, isPending: false });

/** What the server said is wrong with a field, for the parts that show one. */
export function useFieldError(name: string): string | undefined {
  return use(Sending).error?.fields[name];
}

type Props<Name extends string> = {
  /** The mutation this form starts. Its errors appear by themselves, at the field they are about. */
  action: Send;
  /** The heading of a failure that is not about one field: "The note was not created". */
  failed: string;
  /** Gets the text of every field by its name. */
  onSubmit: (values: Record<Name, string>) => void;
  children: ReactNode;
};

export function Form<Name extends string>({ action, failed, onSubmit, children }: Props<Name>) {
  const [sent, setSent] = useState<string[]>([]);
  const form = useRef<HTMLFormElement>(null);
  const { error, isPending } = action;

  // The reader goes on typing at the first field that is wrong.
  useEffect(() => {
    if (error !== null) form.current?.querySelector<HTMLElement>("[aria-invalid=true]")?.focus();
  }, [error]);

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (isPending) return;
    const values = [...new FormData(event.currentTarget)].map(([name, value]) => [
      name,
      `${value}`,
    ]);
    setSent(values.map(([name = ""]) => name));
    onSubmit(Object.fromEntries(values));
  }

  const fields = Object.entries(error?.fields ?? {});
  // An error about something this form does not ask for has no field to stand at.
  const homeless = fields.filter(([name]) => !sent.includes(name));
  return (
    <Sending value={action}>
      <form ref={form} noValidate onSubmit={submit} className="grid max-w-150 gap-6">
        {error !== null && (fields.length === 0 || homeless.length > 0) && (
          <Notice kind="bad" title={failed}>
            {error.message}
            {homeless.map(([name, message]) => (
              <p key={name}>{`${name}: ${message}`}</p>
            ))}
          </Notice>
        )}
        {children}
      </form>
    </Sending>
  );
}

/** The end of a form: the button that sends it, then the ways out. */
export function FormActions({ submit, children }: { submit: string; children?: ReactNode }) {
  const { isPending } = use(Sending);
  return (
    <div className="flex flex-wrap gap-2 border-line border-t pt-6">
      <Button type="submit" look="primary" isBusy={isPending}>
        {submit}
      </Button>
      {children}
    </div>
  );
}
