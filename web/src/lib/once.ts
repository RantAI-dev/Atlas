import type { UseMutationResult } from "@tanstack/react-query";
import { useRef } from "react";
import type { ApiError } from "../contracts/client";

/** What a `useMutation` of a feature gives back. */
export type Action<Input, Data> = Pick<
  UseMutationResult<Data, ApiError, Input>,
  "mutate" | "error" | "isPending" | "submittedAt"
>;

/**
 * Sends an action, and nothing more until the answer is there. `isPending` alone is too late for that:
 * the second click of a double click comes before the screen is drawn again.
 */
export function useOnce<Input, Data>(action: Action<Input, Data>) {
  const isSending = useRef(false);
  return (input: Input, onDone?: (data: Data) => void) => {
    if (isSending.current) return;
    isSending.current = true;
    action.mutate(input, {
      onSuccess: (data) => onDone?.(data),
      onSettled: () => {
        isSending.current = false;
      },
    });
  };
}
