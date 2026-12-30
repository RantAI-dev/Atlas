import { Status } from "../../ui";
import type { Note } from "./queries";

export function NoteStatus({ note }: { note: Note }) {
  return note.isLocked ? <Status kind="off">Locked</Status> : <Status kind="on">Open</Status>;
}
