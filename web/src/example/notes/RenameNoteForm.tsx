import { Button, Form, FormActions, TextField } from "../../ui";
import { type Note, useRenameNote } from "./queries";

export function RenameNoteForm({ note, onDone }: { note: Note; onDone: () => void }) {
  const rename = useRenameNote(note.id);
  return (
    <Form
      action={rename}
      failed="The note was not renamed"
      input={(text) => ({ name: text("name") })}
      onDone={onDone}
    >
      <TextField label="Name" name="name" defaultValue={note.name} />
      <FormActions submit="Save name">
        <Button look="quiet" onClick={onDone}>
          Cancel
        </Button>
      </FormActions>
    </Form>
  );
}
