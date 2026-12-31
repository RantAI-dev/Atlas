import { CircleAlert } from "lucide-react";
import { type ReactNode, useId } from "react";
import { useFieldError } from "./Form";

type Props = {
  label: string;
  /** The field of the request. An error of the server about it is shown here, in place of the hint. */
  name: string;
  type?: "text" | "password" | "number";
  defaultValue?: string | undefined;
  /** What to know before typing. */
  hint?: ReactNode;
  /** Shown inside at the end: `GiB`. */
  unit?: string;
  isOptional?: boolean;
  /** What a password manager may fill in. Left out: nothing. */
  autoComplete?: "username" | "current-password" | "new-password";
};

export function TextField(props: Props) {
  const { label, name, type = "text", defaultValue, hint, unit, isOptional } = props;
  const { autoComplete = "off" } = props;
  const id = useId();
  const { error, onChange } = useFieldError(name);
  const note = error ?? hint;
  return (
    <div className="grid content-start gap-1.5">
      <label htmlFor={id} className="font-medium">
        {label}
        {isOptional && <span className="font-normal text-muted"> (optional)</span>}
      </label>
      <div className="relative">
        <input
          {...{ id, name, type, defaultValue, onChange, autoComplete }}
          aria-invalid={error !== undefined}
          aria-describedby={note === undefined ? undefined : `${id}-note`}
          autoCapitalize="none"
          spellCheck={false}
          step={type === "number" ? "any" : undefined}
          className={`h-9 w-full rounded-control border border-control bg-ink/3 px-2.5 aria-invalid:border-bad ${unit === undefined ? "" : "pr-12"}`}
        />
        {unit !== undefined && (
          <span className="pointer-events-none absolute inset-y-0 right-2.5 flex items-center text-muted">
            {unit}
          </span>
        )}
      </div>
      {note !== undefined && (
        <p
          id={`${id}-note`}
          className={`flex gap-1.5 text-note ${error === undefined ? "text-muted" : "text-bad"}`}
        >
          {error !== undefined && <CircleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" />}
          {note}
        </p>
      )}
    </div>
  );
}
