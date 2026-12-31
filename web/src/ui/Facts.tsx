import { Fragment, type ReactNode } from "react";

/** What is known about one thing, as pairs: `<Facts of={[["Created", formatMoment(vm.createdAt)]]} />`. */
export function Facts({ of }: { of: [label: string, value: ReactNode][] }) {
  return (
    <dl className="grid max-w-180 grid-cols-[7.5rem_minmax(0,1fr)] md:grid-cols-[10.5rem_minmax(0,1fr)]">
      {of.map(([label, value]) => (
        <Fragment key={label}>
          <dt className="border-line border-b py-2.5 text-muted">{label}</dt>
          <dd className="break-words border-line border-b py-2.5">{value}</dd>
        </Fragment>
      ))}
    </dl>
  );
}
