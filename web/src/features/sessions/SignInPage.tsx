import { Entrance, Form, Submit, TextField } from "../../ui";
import { useSignIn } from "./queries";

export function SignInPage() {
  const signIn = useSignIn();
  return (
    <Entrance title="Sign in">
      <Form
        action={signIn}
        input={(text) => ({ name: text("name"), password: text("password") })}
        onDone={() => undefined}
      >
        <div className="grid gap-4">
          <TextField label="Account" name="name" autoComplete="username" />
          <TextField
            label="Password"
            name="password"
            type="password"
            autoComplete="current-password"
          />
          <Submit>Sign in</Submit>
        </div>
      </Form>
    </Entrance>
  );
}
