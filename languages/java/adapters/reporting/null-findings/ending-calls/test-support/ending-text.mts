import { textIndex } from '../../../source-facts/source-index.mts';
import { endingCalls } from '../ending-calls.mts';

/** The file name a single-text case is read as. */
export const FILE = 'Ctl.java';

/** Whether the `if` on `line` of one Java text ends in a call that never returns. */
export function endsAt(text: string, line: number, neverReturns: readonly string[] = []): boolean {
  return endingCalls(textIndex([{ file: FILE, text }]), neverReturns).endsIfAt(FILE, line);
}

/** The same over several files, for the `if` on `line` of `file`. */
export function endsIn(
  files: Readonly<Record<string, string>>,
  [file, line]: readonly [string, number],
  neverReturns: readonly string[] = [],
): boolean {
  const texts = Object.entries(files).map(([name, text]) => ({ file: name, text }));
  return endingCalls(textIndex(texts), neverReturns).endsIfAt(file, line);
}
