import { RefreshCw } from "lucide-react";
import type { ReactNode } from "react";
import type { ApiError } from "../contracts/client";
import { Button } from "./Button";
import { Notice } from "./Notice";

type Props = {
  /** What could not be loaded: "The virtual machines could not be loaded". */
  title: string;
  error: ApiError;
  retry: () => void;
  /** What it does not mean, when a reader could fear worse. Otherwise the server's sentence. */
  children?: ReactNode;
};

/** In the place of something that could not be loaded. */
export function Failed({ title, error, retry, children = error.message }: Props) {
  return (
    <div className="grid gap-4">
      <Notice
        kind="bad"
        title={title}
        actions={
          <Button icon={RefreshCw} onClick={retry}>
            Try again
          </Button>
        }
      >
        {children}
      </Notice>
      {error.requestId !== undefined && (
        <p className="text-muted text-note">
          Request id <span className="select-all font-mono">{error.requestId}</span>
        </p>
      )}
    </div>
  );
}

/** Above something that was loaded before and could not be loaded again. */
export function Outdated({
  what,
  error,
  retry,
}: Pick<Props, "error" | "retry"> & { what: string }) {
  return (
    <Failed title={`${what} could not be refreshed`} error={error} retry={retry}>
      What you see here may have changed since.
    </Failed>
  );
}
