import { Link } from "@tanstack/react-router";
import type { LucideIcon } from "lucide-react";
import type { MouseEvent, ReactNode } from "react";

/** The id of the menu, which a button on a small screen opens. */
export const MENU = "menu";

export type NavItem = { to: string; label: string; icon: LucideIcon };

/** On a small screen the menu lies over the page and closes when something is chosen. */
function close(event: MouseEvent<HTMLElement>) {
  const menu = event.currentTarget;
  if (menu.matches(":popover-open")) menu.hidePopover();
}

type Props = {
  nav: NavItem[];
  /** Who is signed in, at the foot of the menu. */
  user?: ReactNode;
  children: ReactNode;
};

/** What stays the same on every screen. The open part of the page comes from `Screen`. */
export function Shell({ nav, user, children }: Props) {
  return (
    <div className="flex min-h-dvh">
      <a
        href="#content"
        className="sr-only rounded-control bg-raised px-3 py-1.5 font-medium focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-10"
      >
        Skip to the content
      </a>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: it only follows a link that was chosen, also with the keyboard */}
      <header
        id={MENU}
        popover="auto"
        onClick={close}
        className="fixed inset-y-0 right-auto left-0 h-dvh w-58 flex-col overflow-y-auto overscroll-contain border-line border-r bg-side px-2 py-2.5 text-ink backdrop:bg-scrim open:flex md:sticky md:top-0 md:flex"
      >
        <p
          translate="no"
          className="mb-4.5 flex h-7 items-center gap-2 px-2 font-semibold text-section"
        >
          <Mark />
          Atlas
        </p>
        <nav aria-label="Main" className="grid">
          {nav.map(({ to, label, icon: Icon }) => (
            <Link
              key={to}
              to={to}
              className="flex h-8 items-center gap-2.5 rounded-control px-2.5 font-medium text-muted hover:bg-sunken hover:text-ink aria-[current=page]:bg-sunken aria-[current=page]:text-ink"
            >
              <Icon aria-hidden className="size-4" />
              {label}
            </Link>
          ))}
        </nav>
        {user !== undefined && (
          <div className="-mx-2 mt-auto border-line border-t px-4 pt-3">{user}</div>
        )}
      </header>
      {children}
    </div>
  );
}

function Mark() {
  return (
    <svg viewBox="0 0 18 18" aria-hidden="true" className="size-4.5">
      <path d="M9 1.2 16.4 16.4h-4.3L9 9.6 5.9 16.4H1.6z" className="fill-link" />
      <path d="M6.9 14.2h4.2l1 2.2H5.9z" fill="currentColor" />
    </svg>
  );
}
