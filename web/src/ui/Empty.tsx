import type { ReactNode } from "react";

type Props = { title: string; children: ReactNode; action?: ReactNode };

/** In the place of a list with nothing in it: what will be here, and how to make the first one. */
export function Empty({ title, children, action }: Props) {
  return (
    <div className="max-w-115 py-12 md:py-18">
      <h2 className="font-semibold text-section">{title}</h2>
      <p className="mt-1.5 text-muted">{children}</p>
      {action !== undefined && <div className="mt-4.5">{action}</div>}
    </div>
  );
}
