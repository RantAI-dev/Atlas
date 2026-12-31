import { createLink } from "@tanstack/react-router";
import { LoaderCircle, type LucideIcon } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";

const looks = {
  primary:
    "bg-primary text-on-primary hover:bg-[color-mix(in_oklab,var(--color-primary)_85%,black)]",
  plain: "border border-control bg-ink/4 hover:bg-ink/10",
  quiet: "hover:bg-sunken",
  danger: "bg-bad/16 text-bad hover:bg-bad/24",
};

type Look = {
  children: ReactNode;
  icon?: LucideIcon;
  /** One `primary` on a screen. `danger` for what cannot be undone, `quiet` for a way out. */
  look?: keyof typeof looks;
  /** Shows only the icon. The text is still its name. */
  isIconOnly?: boolean;
};

const shape =
  "inline-flex h-8 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-control font-medium transition-colors active:translate-y-px disabled:pointer-events-none disabled:opacity-50";

type ButtonProps = Look & {
  onClick?: (() => void) | undefined;
  type?: "button" | "submit";
  /** While the action runs: the button cannot be pressed again. */
  isBusy?: boolean;
};

export function Button(props: ButtonProps) {
  const { children, icon, look = "plain", type = "button", isBusy = false, onClick } = props;
  const { isIconOnly = false } = props;
  const Icon = isBusy ? LoaderCircle : icon;
  return (
    <button
      type={type}
      onClick={onClick}
      disabled={isBusy}
      title={isIconOnly && typeof children === "string" ? children : undefined}
      className={`${shape} ${looks[look]} ${isIconOnly ? "w-8" : "px-3"}`}
    >
      {Icon && (
        <Icon aria-hidden className={`size-4 ${isBusy ? "motion-safe:animate-spin" : ""}`} />
      )}
      {isIconOnly ? <span className="sr-only">{children}</span> : children}
    </button>
  );
}

type AnchorProps = Omit<Look, "isIconOnly"> & ComponentProps<"a">;

function Anchor({ children, icon: Icon, look = "plain", ...rest }: AnchorProps) {
  return (
    <a {...rest} className={`${shape} ${looks[look]} px-3`}>
      {Icon && <Icon aria-hidden className="size-4" />}
      {children}
    </a>
  );
}

/** A button that goes to another screen: `<ButtonLink to="/vms/create">Create VM</ButtonLink>`. */
export const ButtonLink = createLink(Anchor);
