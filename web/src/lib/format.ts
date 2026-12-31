const moment = new Intl.DateTimeFormat("en", { dateStyle: "medium", timeStyle: "short" });

/** An instant of the API (`2026-11-11T08:30:00.000Z`) in the reader's own time zone. */
export function formatMoment(instant: string): string {
  return moment.format(new Date(instant));
}
