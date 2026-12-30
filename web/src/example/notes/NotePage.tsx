import { Lock, Pencil } from "lucide-react";
import { useState } from "react";
import { formatMoment } from "../../lib/format";
import { ActionError, Button, Facts, Loaded, Screen } from "../../ui";
import { NoteStatus } from "./NoteStatus";
import { useLockNote, useNote } from "./queries";
import { RenameNoteForm } from "./RenameNoteForm";

export function NotePage({ id }: { id: string }) {
  const note = useNote(id);
  const lock = useLockNote(id);
  const [isRenaming, setIsRenaming] = useState(false);
  const actions = (
    <>
      <Button icon={Pencil} onClick={() => setIsRenaming(true)}>
        Rename
      </Button>
      <Button icon={Lock} onClick={() => lock.mutate()} isBusy={lock.isPending}>
        Lock
      </Button>
    </>
  );
  return (
    <Screen
      title={note.data?.name ?? "Note"}
      parent={{ to: "/notes", label: "Notes" }}
      actions={note.data?.isLocked === false && !isRenaming && actions}
    >
      <ActionError title="The note was not locked" of={[lock]} />
      <Loaded query={note} what="The note">
        {(note) =>
          isRenaming ? (
            <RenameNoteForm note={note} onDone={() => setIsRenaming(false)} />
          ) : (
            <Facts
              of={[
                ["Status", <NoteStatus key="status" note={note} />],
                ["Created", formatMoment(note.createdAt)],
                ["Last change", formatMoment(note.updatedAt)],
              ]}
            />
          )
        }
      </Loaded>
    </Screen>
  );
}
