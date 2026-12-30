import type { ApiError } from "../contracts/client";
import { Notice } from "./Notice";

type Action = { error: ApiError | null; submittedAt: number };

/**
 * Why the last of these actions was refused. Give it every action of the screen that is not in a
 * form, so that an old refusal goes away when the reader does something else.
 */
export function ActionError({ title, of }: { title: string; of: [Action, ...Action[]] }) {
  const { error } = of.reduce((last, one) => (one.submittedAt > last.submittedAt ? one : last));
  if (error === null) return null;
  return (
    <Notice kind="bad" title={title}>
      {error.message}
    </Notice>
  );
}
