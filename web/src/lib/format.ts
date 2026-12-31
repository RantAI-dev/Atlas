const day = new Intl.DateTimeFormat("en-GB", { dateStyle: "long" });
const time = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });

/** An instant of the API in the reader's own time zone: `27 December 2026, 09:14`. */
export function formatMoment(instant: string): string {
  const moment = new Date(instant);
  return `${day.format(moment)}, ${time.format(moment)}`;
}

/** An amount of memory that the API gives in MiB: `512 MiB`, `4 GiB`, `1.5 GiB`. */
export function formatMemory(mib: number): string {
  return mib < 1024 ? `${mib} MiB` : `${Math.round((mib / 1024) * 100) / 100} GiB`;
}

/** `1 CPU`, `2 CPUs`. */
export function formatCount(count: number, one: string): string {
  return `${count} ${one}${count === 1 ? "" : "s"}`;
}
