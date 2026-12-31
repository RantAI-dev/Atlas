import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { type ApiError, api, read, type Schema } from "../../contracts/client";
import { usePages } from "../../lib/pages";

export type Vm = Schema<"VmView">;
export type Image = Schema<"ImageView">;
type VmInput = Schema<"VmInput">;

/** The start of every key here, so that one line makes all of them fresh after a change. */
const KEY = "vms";

/** A VM changes by itself. What it does is on the screen within 2 seconds: the server knows it after one. */
const refetchInterval = 1000;

export function useVms() {
  return usePages([KEY], (query) => read(api.GET("/v1/vms", { params: { query } })), {
    refetchInterval,
  });
}

export function useVm(id: string) {
  return useQuery<Vm, ApiError>({
    queryKey: [KEY, id],
    queryFn: () => read(api.GET("/v1/vms/{id}", { params: { path: { id } } })),
    refetchInterval,
  });
}

export function useCreateVm() {
  const client = useQueryClient();
  return useMutation<Vm, ApiError, VmInput>({
    mutationFn: (body) => read(api.POST("/v1/vms", { body })),
    onSuccess: () => client.invalidateQueries({ queryKey: [KEY] }),
  });
}

/** What a VM can start from. */
export function useImages() {
  return useQuery<Image[], ApiError>({
    queryKey: ["images"],
    queryFn: async () => {
      const query = { limit: 100 };
      return (await read(api.GET("/v1/images", { params: { query } }))).data;
    },
  });
}
