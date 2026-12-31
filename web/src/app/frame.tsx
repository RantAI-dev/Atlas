import { Outlet } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { ButtonLink, Empty, type NavItem, Notice, Screen, Shell } from "../ui";

/** What is around every screen, and in its place when there is none or when it broke. */
export function frame(nav: NavItem[], user?: ReactNode) {
  return {
    component: () => (
      <Shell nav={nav} user={user}>
        <Outlet />
      </Shell>
    ),
    notFoundComponent: NotFound,
  };
}

function NotFound() {
  return (
    <Screen title="Page not found">
      <Empty
        title="There is nothing at this address"
        action={<ButtonLink to="/">Go to the start</ButtonLink>}
      >
        The link may be old, or was not copied completely.
      </Empty>
    </Screen>
  );
}

/** A mistake in the console itself. The menu stays, so the reader can go on elsewhere. */
export function Broken() {
  return (
    <Screen title="This screen broke">
      <Notice kind="bad" title="The console made a mistake">
        Reload the page, or open another screen from the menu.
      </Notice>
    </Screen>
  );
}
