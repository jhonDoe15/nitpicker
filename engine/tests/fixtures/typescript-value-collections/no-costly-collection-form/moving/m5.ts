export async function f(doc: Doc, note: Note, ops: Op[]) { for (const op of ops) { const at = note.children.findIndex((c) => c.id === op.id); await doc.replace(note.id, at, op); } }
