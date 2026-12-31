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
import { type Action, sendOnce } from "../lib/once";
import { Button } from "./Button";
import { Notice } from "./Notice";

type Sending = { error: ApiError | null; isPending: boolean };

const Sending = createContext<Sending>({ error: null, isPending: false });

/** For a part that is a field: what is wrong with it, until the reader changes it. */
export function useFieldError(name: string) {
  const { error } = use(Sending);
  const [corrected, setCorrected] = useState<ApiError | null>(null);
  return {
    error: error === corrected ? undefined : error?.fields[name],
    onChange: () => setCorrected(error),
  };
}

type Props<Input, Data> = {
  /** The mutation this form sends. Its errors appear by themselves, at the field they are about. */
  action: Action<Input, Data>;
  /**
   * The heading of a failure that is not about one field: "The note was not created". Left out, what the
   * server says is all there is to say.
   */
  failed?: string;
  /** Makes the request from the fields: `(text) => ({ name: text("name"), cpus: Number(text("cpus")) })`. */
  input: (text: (name: string) => string) => Input;
  onDone: (data: Data) => void;
  children: ReactNode;
};

export function Form<Input, Data>(props: Props<Input, Data>) {
  const { action, failed, input, onDone, children } = props;
  const [asked, setAsked] = useState<string[]>();
  const form = useRef<HTMLFormElement>(null);
  // A failure from before this form was opened is not about it.
  const error = asked === undefined ? null : action.error;

  // The reader goes on typing at the first field that is wrong.
  useEffect(() => {
    if (error !== null) form.current?.querySelector<HTMLElement>("[aria-invalid=true]")?.focus();
  }, [error]);

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const values = new FormData(event.currentTarget);
    setAsked([...values.keys()]);
    const text = (name: string) => {
      const value = values.get(name);
      if (value === null) throw new Error(`the form has no field "${name}"`);
      return String(value);
    };
    sendOnce(action, input(text), onDone);
  }

  const fields = Object.entries(error?.fields ?? {});
  // An error about something this form does not ask for has no field to stand at.
  const homeless = fields.filter(([name]) => !asked?.includes(name));
  return (
    <Sending value={{ error, isPending: action.isPending }}>
      <form ref={form} noValidate onSubmit={submit} className="grid max-w-150 gap-6">
        {error !== null && (fields.length === 0 || homeless.length > 0) && (
          <Notice kind="bad" title={failed ?? error.message}>
            {failed !== undefined && error.message}
            {homeless.map(([name, message]) => (
              <p key={name}>{name === "" ? message : `${name}: ${message}`}</p>
            ))}
          </Notice>
        )}
        {children}
      </form>
    </Sending>
  );
}

/** The button that sends a form. */
export function Submit({ children }: { children: string }) {
  const { isPending } = use(Sending);
  return (
    <Button type="submit" look="primary" isBusy={isPending}>
      {children}
    </Button>
  );
}

/** The end of a form: the button that sends it, then the ways out. */
export function FormActions({ submit, children }: { submit: string; children?: ReactNode }) {
  return (
    <div className="flex flex-wrap gap-2 border-line border-t pt-6">
      <Submit>{submit}</Submit>
      {children}
    </div>
  );
}
