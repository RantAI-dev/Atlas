import { createRoute, createRouter, redirect } from "@tanstack/react-router";
import { SignedIn, User } from "../features/sessions";
import { vms } from "../features/vms";
import { root } from "../lib/root";
import { Broken, frame } from "./frame";

const home = createRoute({
  getParentRoute: () => root,
  path: "/",
  beforeLoad: () => {
    throw redirect({ to: "/vms" });
  },
});

// The menu, in its order.
const inside = frame([vms.nav], <User />);

root.update({
  ...inside,
  component: () => <SignedIn>{inside.component()}</SignedIn>,
});

export const router = createRouter({
  // Every feature adds its routes here.
  routeTree: root.addChildren([home, ...vms.routes]),
  defaultErrorComponent: Broken,
});

declare module "@tanstack/react-router" {
  // Every link in the console is checked against these routes.
  interface Register {
    router: typeof router;
  }
}
