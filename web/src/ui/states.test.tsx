import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { ApiError } from "../contracts/client";
import type { Pages } from "../lib/pages";
import { Loaded } from "./Loaded";
import { PagedTable } from "./PagedTable";

afterEach(cleanup);

const down = new ApiError("unavailable", "Atlas is not available right now.");
const vm = { id: "1", name: "web-01" };

function table(state: Partial<Pages<typeof vm>>) {
  const pages: Pages<typeof vm> = {
    rows: undefined,
    error: null,
    hasFailedOnMore: false,
    retry: () => undefined,
    more: undefined,
    isLoadingMore: false,
    ...state,
  };
  const columns = [{ head: "Name", cell: (row: typeof vm) => row.name }];
  return render(
    <PagedTable what="The VMs" pages={pages} columns={columns} empty={<p>None yet</p>} />,
  );
}

test("a list that failed never looks empty", () => {
  const view = table({ rows: [], error: down });
  expect(view.queryByText("None yet")).toBeNull();
  expect(view.getByRole("alert").textContent).toContain("The VMs could not be refreshed");
});

test("a failed refresh keeps the rows and says that they may be old", () => {
  let retried = 0;
  const retry = () => {
    retried += 1;
  };
  const view = table({ rows: [vm], error: down, retry });
  expect(view.getByText("web-01")).toBeTruthy();
  expect(view.getByRole("alert").textContent).toContain("could not be refreshed");
  fireEvent.click(view.getByRole("button", { name: "Try again" }));
  expect(retried).toBe(1);
});

test("a failed refresh of one thing keeps it and says that it may be old", () => {
  const query = { data: vm, error: down, refetch: () => undefined };
  const view = render(
    <Loaded query={query} what="The VM">
      {(one) => <p>{one.name}</p>}
    </Loaded>,
  );
  expect(view.getByText("web-01")).toBeTruthy();
  expect(view.getByRole("alert").textContent).toContain("The VM could not be refreshed");
});
