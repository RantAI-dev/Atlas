import type { ReactNode } from "react";
import { Mark } from "./Mark";

/** What somebody sees who is not signed in: the name of the product, and the way in. */
export function Entrance({ title, children }: { title: string; children: ReactNode }) {
  return (
    <main className="mx-auto grid min-h-dvh max-w-85 content-center gap-6 px-4 py-12 sm:px-0">
      <title>{`${title} · Atlas`}</title>
      <h1 translate="no" className="flex items-center gap-2.5 font-semibold text-title">
        <Mark className="size-6" />
        Atlas
        <span className="sr-only">: {title}</span>
      </h1>
      {children}
    </main>
  );
}
