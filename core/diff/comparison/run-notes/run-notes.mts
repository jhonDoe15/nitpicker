import { requiredString } from '../schema/values.mts';
import { parseEntryList } from './entry-list.mts';

/** A line an analyzer reports about how its run went, such as which tool steps it skipped and why. */
export type RunNote = { readonly tool: string; readonly message: string };
type RunNoteEntry = RunNote & {
  readonly snapshot: string;
  readonly rule: string;
  readonly path: string;
};

const RUN_NOTE_FIELDS = new Set(['tool', 'message']);

/** Reads the optional `runNotes` list of an analyzer report; anything but `{ tool, message }` strings is an error. */
export function parseRunNotes(value: unknown, context: string): { runNotes?: RunNote[] } {
  const runNotes = parseEntryList(value, context, {
    fields: RUN_NOTE_FIELDS,
    read: (entry, where) => ({
      tool: requiredString(entry['tool'], `${where}.tool`),
      message: requiredString(entry['message'], `${where}.message`),
    }),
  });
  return runNotes === undefined ? {} : { runNotes };
}

export const RUN_NOTE_RULE = 'run-note';

/** The run notes of a run's analyzer reports as report notes, in analyzer order. */
export function runNoteEntries(
  reports: ReadonlyMap<string, { readonly runNotes?: readonly RunNote[] | undefined }>,
  snapshot: string,
): RunNoteEntry[] {
  return [...reports.values()].flatMap(({ runNotes = [] }) =>
    runNotes.map(({ tool, message }) => ({
      tool,
      snapshot,
      rule: RUN_NOTE_RULE,
      path: '.',
      message,
    })),
  );
}
