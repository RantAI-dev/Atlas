import { CircleUser, LogOut } from "lucide-react";
import { ActionButton } from "../../ui";
import { type Session, useSession, useSignOut } from "./queries";

const roles: Record<Session["role"], string> = {
  viewer: "Viewer",
  developer: "Developer",
  admin: "Administrator",
};

/** Who is signed in, at the foot of the menu. */
export function User() {
  const { data } = useSession();
  const signOut = useSignOut();
  if (data === undefined) return null;
  return (
    <div className="flex items-center gap-2.5">
      <CircleUser aria-hidden className="size-4 shrink-0" />
      <div className="min-w-0 flex-1">
        <p className="truncate">{data.name}</p>
        <p className="text-muted text-note">{roles[data.role]}</p>
      </div>
      <ActionButton icon={LogOut} look="quiet" isIconOnly action={signOut}>
        Sign out
      </ActionButton>
    </div>
  );
}
