import { createRoute, createRouter } from "@tanstack/react-router";
import { root } from "../lib/root";
import { Empty, type NavItem, Screen } from "../ui";
import { Broken, frame } from "./frame";

/** The menu, in its order: `[vms.nav, images.nav]`. */
const nav: NavItem[] = [];

const home = createRoute({
  getParentRoute: () => root,
  path: "/",
  component: () => (
    <Screen title="Atlas">
      <Empty title="No features yet">
        The first screen here will be the list of virtual machines.
      </Empty>
    </Screen>
  ),
});

root.update(frame(nav));

export const router = createRouter({
  // Every feature adds its routes: `[home, ...vms.routes]`.
  routeTree: root.addChildren([home]),
  defaultErrorComponent: Broken,
});

declare module "@tanstack/react-router" {
  // Every link in the console is checked against these routes.
  interface Register {
    router: typeof router;
  }
}
