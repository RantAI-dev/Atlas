import type { UseMutationResult } from "@tanstack/react-query";
import type { ApiError } from "../contracts/client";

/** What a `useMutation` of a feature gives back. */
export type Action<Input, Data> = Pick<
  UseMutationResult<Data, ApiError, Input>,
  "mutate" | "error" | "isPending" | "submittedAt"
>;

// By `mutate`, which stays the same as long as the mutation does: two buttons of one action count as one.
const sending = new WeakSet<object>();

/**
 * Sends an action, and nothing more until the answer is there. `isPending` alone is too late for that:
 * the second click of a double click comes before the screen is drawn again.
 */
export function sendOnce<Input, Data>(
  { mutate }: Action<Input, Data>,
  input: Input,
  onDone?: (data: Data) => void,
) {
  if (sending.has(mutate)) return;
  sending.add(mutate);
  mutate(input, {
    onSuccess: (data) => onDone?.(data),
    onSettled: () => sending.delete(mutate),
  });
}
