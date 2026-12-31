import { existsSync, lstatSync, readFileSync } from 'node:fs';
import type { PlannedFix } from '../typed/fix-types.mts';
import { MODE_MASK, currentOf, holdsFixed, savedOf } from './restore.mts';
import type {
  Journal,
  EditedLines,
  FixedState,
  JournalEdit,
  JournalEntry,
  JournalEvent,
  JournalWriter,
  Located,
  Original,
} from './journal-types.mts';
import { applyFixes } from '../engine/edits/apply-edits.mts';
import { checkRealPath } from '../engine/edits/real-paths.mts';
import { indexListing } from '../engine/edits/untrack.mts';
import { sourceOf } from '../engine/edits/check-fixes.mts';
import { isStrictlyInside } from '../../../shared/filesystem.mts';
import { appendAll } from '../../../shared/lists/lists.mts';
import { isLeftOut, originalEditLines } from '../lines/edit-lines.mts';

export function createJournal(projectRoot: string): Journal {
  return {
    projectRoot,
    originals: new Map(),
    fixed: new Map(),
    indexListings: new Map(),
    events: [],
    leftOut: [],
    savers: [],
  };
}

function missingTop(projectRoot: string, file: string) {
  return [...file.matchAll(/[\\/]/gu)]
    .map((separator) => file.slice(0, separator.index))
    .filter((directory) => isStrictlyInside(projectRoot, directory))
    .find((directory) => !existsSync(directory));
}

export function locate(projectRoot: string, name: string): Located {
  try {
    return { file: checkRealPath(projectRoot, name), error: undefined };
  } catch (error) {
    return { file: undefined, error };
  }
}

function readOriginal(projectRoot: string, file: string): Original | undefined {
  const stats = lstatSync(file, { throwIfNoEntry: false });
  if (stats === undefined) {
    return { createdUnder: missingTop(projectRoot, file) };
  }
  return stats.isFile() ? { bytes: readFileSync(file), mode: stats.mode & MODE_MASK } : undefined;
}

function namesOf(edit: JournalEdit) {
  return edit.type === 'move' ? [edit.from, edit.to] : [sourceOf(edit)];
}

function noteOriginal(journal: Journal, name: string) {
  const { projectRoot, originals } = journal;
  const { file } = locate(projectRoot, name);
  if (file === undefined || originals.has(file)) {
    return;
  }
  const original = readOriginal(projectRoot, file);
  if (original !== undefined) {
    originals.set(file, original);
  }
}

function noteIndex(journal: Journal, name: string) {
  if (!journal.indexListings.has(name)) {
    journal.indexListings.set(name, indexListing(journal.projectRoot, name));
  }
}

type JournalFinding = NonNullable<PlannedFix['finding']>;

function findingKey({ tool, rule, path: name, line }: JournalFinding) {
  return `${tool}\0${rule}\0${name}\0${String(line)}`;
}

function noteOriginals(journal: Journal, entries: readonly JournalEntry[]) {
  const edits = entries.flatMap(({ fix }) => fix.edits);
  for (const name of edits.flatMap(namesOf)) {
    noteOriginal(journal, name);
  }
  for (const edit of edits) {
    if (edit.type === 'untrack') {
      noteIndex(journal, edit.path);
    }
  }
}

function journaledFiles(journal: Journal, entries: readonly JournalEntry[]) {
  const names = entries.flatMap(({ fix }) => fix.edits.flatMap(namesOf));
  return [...new Set(names)].flatMap((name) => {
    const { file } = locate(journal.projectRoot, name);
    const original = file === undefined ? undefined : journal.originals.get(file);
    return file === undefined || original === undefined ? [] : [{ file, original }];
  });
}

function stateOf(original: Original): FixedState {
  return savedOf(original) ?? { gone: true };
}

export function noteRestored(journal: Journal, file: string, original: Original): void {
  journal.fixed.set(file, stateOf(original));
}

function noteOutsideEdits(journal: Journal, entries: readonly JournalEntry[]) {
  for (const { file, original } of journaledFiles(journal, entries)) {
    const left = journal.fixed.get(file) ?? stateOf(original);
    if (!holdsFixed(currentOf(file), left)) {
      journal.fixed.set(file, { edited: true });
    }
  }
}

function noteFixed(journal: Journal, applied: readonly JournalEntry[]) {
  for (const { file } of journaledFiles(journal, applied)) {
    const fixed = journal.fixed.get(file);
    if (fixed === undefined || !('edited' in fixed)) {
      journal.fixed.set(file, currentOf(file) ?? { gone: true });
    }
  }
}

function originalText(journal: Journal, name: string): string | undefined {
  const { file } = locate(journal.projectRoot, name);
  const original = file === undefined ? undefined : journal.originals.get(file);
  return original !== undefined && 'bytes' in original
    ? original.bytes.toString('utf8')
    : undefined;
}

function alsoFindingsOf({ finding, alsoFixes = [] }: JournalEntry['fix']): JournalFinding[] {
  const seen = new Set(finding === undefined ? [] : [findingKey(finding)]);
  const found: JournalFinding[] = [];
  for (const other of alsoFixes) {
    if (!seen.has(findingKey(other))) {
      seen.add(findingKey(other));
      found.push(other);
    }
  }
  return found;
}

function eventOf(
  entry: JournalEntry,
  tool: string | undefined,
  lines: EditedLines | undefined,
): JournalEvent {
  const files = [...new Set(entry.fix.edits.flatMap(namesOf))];
  if (entry.recipe === undefined) {
    return { tool, safety: 'safe', files };
  }
  const also = alsoFindingsOf(entry.fix);
  return {
    recipe: entry.recipe,
    safety: entry.safety,
    ...(entry.scope === undefined ? {} : { scope: entry.scope }),
    finding: entry.fix.finding,
    ...(also.length === 0 ? {} : { alsoFindings: also }),
    ...(lines === undefined ? {} : { lines }),
    files,
  };
}

function saveAll(journal: Journal) {
  for (const save of journal.savers) {
    save();
  }
}

export function journalWriter(journal: Journal): JournalWriter {
  return {
    projectRoot: journal.projectRoot,
    apply(snapshot, planned, tool) {
      noteOriginals(journal, planned);
      const linesOf = originalEditLines((name) => originalText(journal, name), snapshot);
      const lines = new Map(planned.map((entry) => [entry, linesOf(entry)]));
      const entries = planned.filter(
        (entry) => !isLeftOut(journal.leftOut, entry, lines.get(entry)),
      );
      noteOutsideEdits(journal, entries);
      saveAll(journal);
      const result = applyFixes(journal.projectRoot, snapshot, entries);
      noteFixed(journal, result.applied);
      saveAll(journal);
      const { events } = journal;
      appendAll(
        events,
        result.applied.map((entry) => eventOf(entry, tool, lines.get(entry))),
      );
      return result;
    },
  };
}
