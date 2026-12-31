import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { type ApiError, api, read, type Schema } from "../../contracts/client";
import { SESSION } from "../../lib/query-client";

export type Session = Schema<"SessionView">;
type SignInInput = Schema<"SignInInput">;

export function useSession() {
  return useQuery<Session, ApiError>({
    queryKey: [SESSION],
    queryFn: () => read(api.GET("/v1/session")),
    // Any load that fails because it has ended asks again: see newQueryClient.
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export function useSignIn() {
  const client = useQueryClient();
  return useMutation<Session, ApiError, SignInInput>({
    mutationFn: (body) => read(api.POST("/v1/session", { body })),
    onSuccess: (session) => {
      // Nothing that somebody else saw here before.
      client.removeQueries({ predicate: ({ queryKey }) => queryKey[0] !== SESSION });
      client.setQueryData([SESSION], session);
    },
  });
}

export function useSignOut() {
  const client = useQueryClient();
  return useMutation<unknown, ApiError, void>({
    mutationFn: () => read(api.DELETE("/v1/session")),
    // Also when it was refused: then the session may have ended by itself.
    onSettled: () => client.resetQueries({ queryKey: [SESSION] }),
  });
}
