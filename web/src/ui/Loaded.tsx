import type { ReactNode } from "react";
import type { ApiError } from "../contracts/client";
import { Failed } from "./Failed";
import { Loading } from "./Loading";

type Props<Data> = {
  /** What `useQuery` gave back. */
  query: { data: Data | undefined; error: ApiError | null; refetch: () => unknown };
  /** What it is, for the sentence when it fails: "The virtual machine". */
  what: string;
  children: (data: Data) => ReactNode;
};

/** One thing of the API, with its loading and failed states. For a list there is `PagedTable`. */
export function Loaded<Data>({ query, what, children }: Props<Data>) {
  const { data, error, refetch } = query;
  // What is already on the screen stays there when a later refresh fails.
  if (data !== undefined) return children(data);
  if (error === null) return <Loading />;
  return (
    <Failed title={`${what} could not be loaded`} error={error} retry={() => void refetch()} />
  );
}
