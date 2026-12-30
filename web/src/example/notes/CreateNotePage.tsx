import { useNavigate } from "@tanstack/react-router";
import { ButtonLink, Form, FormActions, Screen, TextField } from "../../ui";
import { useCreateNote } from "./queries";

export function CreateNotePage() {
  const create = useCreateNote();
  const navigate = useNavigate();
  return (
    <Screen title="Create note" parent={{ to: "/notes", label: "Notes" }}>
      <Form
        action={create}
        failed="The note was not created"
        onSubmit={(values: Record<"name", string>) =>
          create.mutate(values, {
            onSuccess: ({ id }) => navigate({ to: "/notes/$id", params: { id } }),
          })
        }
      >
        <TextField label="Name" name="name" hint="Unique in the project." />
        <FormActions submit="Create note">
          <ButtonLink to="/notes" look="quiet">
            Cancel
          </ButtonLink>
        </FormActions>
      </Form>
    </Screen>
  );
}
