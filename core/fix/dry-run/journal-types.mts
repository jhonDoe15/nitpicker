import { fieldOf, listOf, numberOr, parseJson, textOf } from '../../../shared/values/readers.mts';
import type { FixEntry, RecipeEdit, Snapshot } from '../typed/edit-types.mts';
import type { PlannedFix } from '../typed/fix-types.mts';
import type { EditedLines, LeftOutFix } from '../lines/edit-lines.mts';

export type { EditedLines, LeftOutFix } from '../lines/edit-lines.mts';

export type FileState = { readonly bytes: Buffer; readonly mode: number };

export type Original = FileState | { readonly createdUnder?: string | undefined };

export type FixedState = FileState | { readonly gone: true } | { readonly edited: true };

export type JournalEdit = RecipeEdit;

export type JournalEntry = FixEntry;

type ApplyResult<Entry extends JournalEntry = JournalEntry> = {
  readonly applied: Entry[];
  readonly changedMeanwhile: string[];
  readonly errors: string[];
};

export type JournalEvent = Omit<PlannedFix, 'files'> & {
  readonly files: readonly string[];
  readonly scope?: string | undefined;
  readonly lines?: EditedLines | undefined;
};

export type Journal = {
  readonly projectRoot: string;
  readonly originals: Map<string, Original>;
  readonly fixed: Map<string, FixedState>;
  readonly indexListings: Map<string, string>;
  events: JournalEvent[];
  leftOut: readonly LeftOutFix[];
  readonly savers: (() => void)[];
};

export type Change = {
  readonly name: string;
  readonly before: FileState | undefined;
  readonly after: FileState | undefined;
};

export type JournalWriter = {
  readonly projectRoot: string;
  readonly apply: <Entry extends JournalEntry>(
    snapshot: Snapshot,
    entries: readonly Entry[],
    tool?: string,
  ) => ApplyResult<Entry>;
};

type SavedJournal = {
  readonly projectRoot: string;
  readonly originals: readonly (readonly [string, unknown])[];
  readonly fixed: readonly (readonly [string, unknown])[];
  readonly indexListings: readonly (readonly [string, string])[];
};

function pairsOf(value: unknown): (readonly [string, unknown])[] {
  return listOf(value).map((pair) => [textOf(listOf(pair)[0]), listOf(pair)[1]]);
}

export function savedJournal(text: string): SavedJournal {
  const saved = parseJson(text);
  return {
    projectRoot: textOf(fieldOf(saved, 'projectRoot')),
    originals: pairsOf(fieldOf(saved, 'originals')),
    fixed: pairsOf(fieldOf(saved, 'fixed')),
    indexListings: pairsOf(fieldOf(saved, 'indexListings')).map(([name, listing]) => [
      name,
      textOf(listing),
    ]),
  };
}

function decodedFile(state: unknown): FileState | undefined {
  const bytes = fieldOf(state, 'bytes');
  return typeof bytes === 'string'
    ? { bytes: Buffer.from(bytes, 'base64'), mode: numberOr(fieldOf(state, 'mode'), 0) }
    : undefined;
}

export function decodedOriginal(state: unknown): Original {
  const createdUnder = fieldOf(state, 'createdUnder');
  return decodedFile(state) ?? (typeof createdUnder === 'string' ? { createdUnder } : {});
}

export function decodedFixed(state: unknown): FixedState {
  const absent =
    fieldOf(state, 'edited') === true ? { edited: true as const } : { gone: true as const };
  return decodedFile(state) ?? absent;
}

export type Located =
  | { readonly file: string; readonly error: undefined }
  | { readonly file: undefined; readonly error: unknown };

export type DryRunResult<Result> = {
  readonly result: Result;
  readonly recovered: readonly string[];
  readonly patch: Buffer;
  readonly fixes: readonly PlannedFix[];
  readonly files: string[];
};
