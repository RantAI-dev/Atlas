import type { ReactNode } from "react";
import { Entrance, Failed, Loading } from "../../ui";
import { useSession } from "./queries";
import { SignInPage } from "./SignInPage";

/** What is inside only for somebody who is signed in. The address stays, so signing in goes on there. */
export function SignedIn({ children }: { children: ReactNode }) {
  const { data, error, refetch } = useSession();
  if (error?.code === "unauthenticated") return <SignInPage />;
  if (data !== undefined) return children;
  return (
    <Entrance title="Starting">
      {error === null ? (
        <Loading />
      ) : (
        <Failed title="Atlas could not be opened" error={error} retry={() => void refetch()} />
      )}
    </Entrance>
  );
}
