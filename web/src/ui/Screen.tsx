import { Link } from "@tanstack/react-router";
import { ChevronRight, Menu } from "lucide-react";
import type { ReactNode } from "react";
import { MENU } from "./Shell";

type Props = {
  title: string;
  /** The screen this one belongs to: `{ to: "/vms", label: "Virtual machines" }`. */
  parent?: { to: string; label: string };
  /** Its name in the way back, when the title is a sentence: "Create". */
  crumb?: string;
  /** The state of the thing it shows, a `Status`. */
  status?: ReactNode;
  /** What can be done here. At most one of them is `primary`. */
  actions?: ReactNode;
  children: ReactNode;
};

/** A screen: where the reader is, its title, what can be done on it, and its content. */
export function Screen({ title, crumb = title, parent, status, actions, children }: Props) {
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <title>{`${title} · Atlas`}</title>
      <nav
        aria-label="Breadcrumb"
        className="flex h-12 shrink-0 items-center gap-2 border-line border-b px-3.5 font-medium md:px-6"
      >
        <button
          type="button"
          popoverTarget={MENU}
          aria-label="Open menu"
          className="grid size-8 place-items-center rounded-control text-muted hover:bg-sunken md:hidden"
        >
          <Menu aria-hidden className="size-4" />
        </button>
        {parent !== undefined && (
          <>
            <Link to={parent.to} className="font-normal text-muted hover:text-ink">
              {parent.label}
            </Link>
            <ChevronRight aria-hidden className="size-4 shrink-0 text-muted" />
          </>
        )}
        <span className="truncate" aria-current="page">
          {crumb}
        </span>
      </nav>
      <main
        id="content"
        tabIndex={-1}
        className="outline-none w-full max-w-311 flex-1 px-4 pt-5 pb-12 md:px-8 md:pt-7"
      >
        <header className="mb-5 flex flex-wrap items-start justify-between gap-3">
          <div className="flex min-w-0 flex-wrap items-center gap-x-3">
            <h1 className="min-w-0 break-words text-balance font-semibold text-title">{title}</h1>
            {status}
          </div>
          {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
        </header>
        <div className="grid gap-5">{children}</div>
      </main>
    </div>
  );
}
