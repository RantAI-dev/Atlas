import { CircleAlert, CircleCheck, CircleQuestionMark, Info, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";

const kinds = {
  bad: { icon: CircleAlert, tint: "bg-bad/10 dark:bg-bad/14", color: "text-bad" },
  warn: { icon: TriangleAlert, tint: "bg-warn/10 dark:bg-warn/14", color: "text-warn" },
  unknown: { icon: CircleQuestionMark, tint: "bg-warn/10 dark:bg-warn/14", color: "text-warn" },
  info: { icon: Info, tint: "bg-link/10 dark:bg-link/14", color: "text-link" },
  ok: { icon: CircleCheck, tint: "bg-ok/10 dark:bg-ok/14", color: "text-ok" },
};

type Props = {
  kind: keyof typeof kinds;
  /** What happened, in one sentence. */
  title: string;
  /** What it means, or what to do now. */
  children?: ReactNode;
  actions?: ReactNode;
};

/** Something the reader has to know before going on. */
export function Notice({ kind, title, children, actions }: Props) {
  const { icon: Icon, tint, color } = kinds[kind];
  return (
    <div
      role={kind === "bad" ? "alert" : "status"}
      className={`flex max-w-205 items-start gap-3 rounded-box px-3.5 py-3 ${tint}`}
    >
      <Icon aria-hidden className={`mt-0.5 size-4 shrink-0 ${color}`} />
      <div className="min-w-0 flex-1">
        <p className="font-semibold">{title}</p>
        {children !== undefined && <div className="max-w-[72ch]">{children}</div>}
        {actions !== undefined && <div className="mt-2.5 flex flex-wrap gap-2">{actions}</div>}
      </div>
    </div>
  );
}
