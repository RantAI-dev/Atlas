import { createRoute } from "@tanstack/react-router";
import { NotebookText } from "lucide-react";
import { root } from "../../lib/root";
import type { NavItem } from "../../ui";
import { CreateNotePage } from "./CreateNotePage";
import { NotePage } from "./NotePage";
import { NotesPage } from "./NotesPage";

const list = createRoute({ getParentRoute: () => root, path: "/notes", component: NotesPage });

const create = createRoute({
  getParentRoute: () => root,
  path: "/notes/create",
  component: CreateNotePage,
});

const one = createRoute({
  getParentRoute: () => root,
  path: "/notes/$id",
  component: () => <NotePage id={one.useParams().id} />,
});

/** What the app needs of this feature: its line in the menu and its addresses. */
export const notes = {
  nav: { to: "/notes", label: "Notes", icon: NotebookText } satisfies NavItem,
  routes: [list, create, one] as const,
};
