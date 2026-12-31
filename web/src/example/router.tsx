import { createRoute, createRouter, redirect } from "@tanstack/react-router";
import { Broken, frame } from "../app/frame";
import { root } from "../lib/root";
import { notes } from "./notes";

const home = createRoute({
  getParentRoute: () => root,
  path: "/",
  beforeLoad: () => {
    throw redirect({ to: "/notes" });
  },
});

root.update(frame([notes.nav]));

export const router = createRouter({
  routeTree: root.addChildren([home, ...notes.routes]),
  defaultErrorComponent: Broken,
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
