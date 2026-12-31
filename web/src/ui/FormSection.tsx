import { type ReactNode, useId } from "react";

type Props = {
  title: string;
  /** What to know about these fields together. */
  hint?: string;
  /** Fields that are short and belong together stand beside each other where there is room. */
  columns?: 1 | 2 | 3;
  children: ReactNode;
};

const grids = { 1: "", 2: "sm:grid-cols-2", 3: "sm:grid-cols-3" };

/** Fields of a long form that are about one thing. */
export function FormSection({ title, hint, columns = 1, children }: Props) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="grid gap-3.5 border-line border-t pt-6">
      <div>
        <h2 id={id} className="font-semibold text-section">
          {title}
        </h2>
        {hint !== undefined && <p className="mt-0.5 text-muted">{hint}</p>}
      </div>
      <div className={`grid gap-3.5 ${grids[columns]}`}>{children}</div>
    </section>
  );
}
