import { Plus } from "lucide-react";
import { formatMoment } from "../../lib/format";
import { ButtonLink, type Column, Empty, PagedTable, RowLink, Screen } from "../../ui";
import { NoteStatus } from "./NoteStatus";
import { type Note, useNotes } from "./queries";

const columns: Column<Note>[] = [
  {
    head: "Name",
    cell: (note) => (
      <RowLink to="/notes/$id" params={{ id: note.id }}>
        {note.name}
      </RowLink>
    ),
  },
  { head: "Status", cell: (note) => <NoteStatus note={note} /> },
  { head: "Created", from: "tablet", cell: (note) => formatMoment(note.createdAt) },
];

export function NotesPage() {
  const notes = useNotes();
  const create = (
    <ButtonLink to="/notes/create" look="primary" icon={Plus}>
      Create note
    </ButtonLink>
  );
  const isEmpty = notes.rows?.length === 0;
  return (
    <Screen title="Notes" actions={isEmpty ? undefined : create}>
      <PagedTable
        what="The notes"
        pages={notes}
        columns={columns}
        empty={
          <Empty title="No notes yet" action={create}>
            Write down what the next person on this project has to know.
          </Empty>
        }
      />
    </Screen>
  );
}
