import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { type ApiError, read } from "../../contracts/client";
import { usePages } from "../../lib/pages";
import { api, type Schema } from "../api";

export type Note = Schema<"NoteView">;
type NoteInput = Schema<"NoteInput">;

/** The start of every key here, so that one line makes all of them fresh after a change. */
const KEY = "notes";

export function useNotes() {
  return usePages([KEY], (query) => read(api.GET("/v1/notes", { params: { query } })));
}

export function useNote(id: string) {
  return useQuery<Note, ApiError>({
    queryKey: [KEY, id],
    queryFn: () => read(api.GET("/v1/notes/{id}", { params: { path: { id } } })),
  });
}

export function useCreateNote() {
  const client = useQueryClient();
  return useMutation<Note, ApiError, NoteInput>({
    mutationFn: (body) => read(api.POST("/v1/notes", { body })),
    onSuccess: () => client.invalidateQueries({ queryKey: [KEY] }),
  });
}

export function useRenameNote(id: string) {
  const client = useQueryClient();
  return useMutation<Note, ApiError, NoteInput>({
    mutationFn: (body) => read(api.PATCH("/v1/notes/{id}", { params: { path: { id } }, body })),
    onSuccess: () => client.invalidateQueries({ queryKey: [KEY] }),
  });
}

export function useLockNote(id: string) {
  const client = useQueryClient();
  return useMutation<Note, ApiError, void>({
    mutationFn: () => read(api.POST("/v1/notes/{id}/lock", { params: { path: { id } } })),
    onSuccess: () => client.invalidateQueries({ queryKey: [KEY] }),
  });
}
