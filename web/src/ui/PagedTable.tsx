import { createLink } from "@tanstack/react-router";
import type { ComponentProps, ReactNode } from "react";
import type { Pages } from "../lib/pages";
import { Button } from "./Button";
import { Failed, Outdated } from "./Failed";
import { Loading } from "./Loading";

export type Column<Row> = {
  /** What it is. For a column of actions: "Actions", which only a screen reader says. */
  head: string;
  cell: (row: Row) => ReactNode;
  /** The smallest screen that shows it. Left out: every screen. */
  from?: "tablet" | "desktop";
};

const widths = { tablet: "hidden md:table-cell", desktop: "hidden lg:table-cell" };

type Props<Row> = {
  pages: Pages<Row>;
  columns: Column<Row>[];
  /** What the list holds, for the sentence when it fails: "The virtual machines". */
  what: string;
  /** Shown when there is nothing: an `Empty`. */
  empty: ReactNode;
};

/** A list of the API, with its loading, empty, failed and "show more" states. */
export function PagedTable<Row extends { id: string }>(props: Props<Row>) {
  const { pages, columns, what, empty } = props;
  const { rows, error, hasFailedOnMore, retry, more, isLoadingMore } = pages;
  if (rows === undefined) {
    if (error === null) return <Loading />;
    return <Failed title={`${what} could not be loaded`} error={error} retry={retry} />;
  }
  if (rows.length === 0 && error === null) return empty;
  return (
    <div className="grid justify-items-start gap-4">
      {error !== null && !hasFailedOnMore && <Outdated what={what} error={error} retry={retry} />}
      <table className="w-full border-line border-t">
        <thead>
          <tr className="h-9 border-line border-b text-left text-muted text-note">
            {columns.map(({ head, from }) => (
              <th key={head} scope="col" className={`pr-3 font-medium ${from ? widths[from] : ""}`}>
                {head === "Actions" ? <span className="sr-only">{head}</span> : head}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.id} className="h-12 border-line border-b tabular-nums hover:bg-ink/3">
              {columns.map(({ head, cell, from }) => (
                <td
                  key={head}
                  className={`py-2 pr-3 not-first:whitespace-nowrap ${from ? widths[from] : ""}`}
                >
                  {cell(row)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      {error !== null && hasFailedOnMore && (
        <Failed title="The rest could not be loaded" error={error} retry={retry} />
      )}
      {error === null && more !== undefined && (
        <Button onClick={more} isBusy={isLoadingMore}>
          Show more
        </Button>
      )}
    </div>
  );
}

function Name(props: ComponentProps<"a">) {
  return <a {...props} className="wrap-anywhere font-medium underline-offset-3 hover:underline" />;
}

/** The name of a row, which opens it. */
export const RowLink = createLink(Name);
