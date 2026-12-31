import { CircleAlert } from "lucide-react";
import { type ReactNode, useId } from "react";
import { useFieldError } from "./Form";

type Choice = { value: string; label: string; note?: ReactNode };

type Props = {
  /** What is chosen, for a screen reader: the heading above says it to everybody else. */
  label: string;
  /** The field of the request. An error of the server about it is shown under the choices. */
  name: string;
  of: [Choice, ...Choice[]];
};

/** One of a few things that are worth comparing. The first one is chosen at the start. */
export function Choices({ label, name, of }: Props) {
  const id = useId();
  const { error, onChange } = useFieldError(name);
  return (
    <div className="grid gap-1.5">
      <div
        role="radiogroup"
        aria-label={label}
        aria-describedby={error === undefined ? undefined : `${id}-note`}
        className={`divide-y divide-line overflow-hidden rounded-box border ${error === undefined ? "border-control" : "border-bad"}`}
      >
        {of.map(({ value, label, note }, index) => (
          <label
            key={value}
            className="-outline-offset-2 flex min-h-10.5 cursor-pointer items-center gap-3 px-3.5 py-2.5 hover:bg-ink/3 has-checked:bg-link/14 has-focus-visible:outline-2 has-focus-visible:outline-ring"
          >
            <input
              {...{ name, value, onChange }}
              type="radio"
              defaultChecked={index === 0}
              className="size-4 shrink-0 accent-link outline-none"
            />
            <span className="wrap-anywhere min-w-0 flex-1">{label}</span>
            {note !== undefined && <span className="text-muted text-note">{note}</span>}
          </label>
        ))}
      </div>
      {error !== undefined && (
        <p id={`${id}-note`} className="flex gap-1.5 text-bad text-note">
          <CircleAlert aria-hidden className="mt-0.5 size-3.5 shrink-0" />
          {error}
        </p>
      )}
    </div>
  );
}
