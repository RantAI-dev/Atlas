import {
  CircleAlert,
  CirclePause,
  CirclePlay,
  CircleQuestionMark,
  LoaderCircle,
  PowerOff,
  TriangleAlert,
} from "lucide-react";
import type { ReactNode } from "react";

const kinds = {
  on: { icon: CirclePlay, color: "text-ok" },
  busy: { icon: LoaderCircle, color: "text-link motion-safe:animate-spin" },
  off: { icon: PowerOff, color: "text-muted" },
  held: { icon: CirclePause, color: "text-warn" },
  warn: { icon: TriangleAlert, color: "text-warn" },
  bad: { icon: CircleAlert, color: "text-bad" },
  unknown: { icon: CircleQuestionMark, color: "text-warn" },
};

type Props = { kind: keyof typeof kinds; children: ReactNode };

/** The state of a thing, in words. The icon and its colour only help the eye along. */
export function Status({ kind, children }: Props) {
  const { icon: Icon, color } = kinds[kind];
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap align-bottom">
      <Icon aria-hidden className={`size-4 shrink-0 ${color}`} />
      <span className={kind === "off" ? "text-muted" : ""}>{children}</span>
    </span>
  );
}
