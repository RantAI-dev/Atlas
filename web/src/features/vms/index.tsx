import { createRoute } from "@tanstack/react-router";
import { Server } from "lucide-react";
import { root } from "../../lib/root";
import type { NavItem } from "../../ui";
import { CreateVmPage } from "./CreateVmPage";
import { VmPage } from "./VmPage";
import { VmsPage } from "./VmsPage";

const list = createRoute({ getParentRoute: () => root, path: "/vms", component: VmsPage });

const create = createRoute({
  getParentRoute: () => root,
  path: "/vms/create",
  component: CreateVmPage,
});

const one = createRoute({
  getParentRoute: () => root,
  path: "/vms/$id",
  component: () => <VmPage id={one.useParams().id} />,
});

/** What the app needs of this feature: its line in the menu and its addresses. */
export const vms = {
  nav: { to: "/vms", label: "Virtual machines", icon: Server } satisfies NavItem,
  routes: [list, create, one] as const,
};
