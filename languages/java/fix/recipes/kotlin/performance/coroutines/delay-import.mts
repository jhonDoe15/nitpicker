import type { KotlinEdit, ScannedKotlin } from '../../shared/kotlin-scan.mts';
import { captured } from '../../shared/captured.mts';
import { largest } from '../../../../../../../shared/lists/lists.mts';

const IMPORT = /^[ \t]*import[ \t]+([\w.`*]+)((?:[^\w.`*\n][^\n]*)?)$/gmu;
const DELAY = 'kotlinx.coroutines.delay';
const COROUTINES = 'kotlinx.coroutines.';

type ImportLine = {
  readonly name: string;
  readonly rest: string;
  readonly start: number;
  readonly end: number;
};

function importLines(code: string): readonly ImportLine[] {
  return [...code.matchAll(IMPORT)].map((match) => ({
    name: captured(match, 1),
    rest: captured(match, 2),
    start: match.index,
    end: match.index + match[0].length,
  }));
}

export type DelayImport =
  { readonly usable: false } | { readonly usable: true; readonly edits: readonly KotlinEdit[] };

function addable(code: string, imports: readonly ImportLine[]): boolean {
  const coroutines = imports.some(({ name }) => name.startsWith(COROUTINES));
  const foreign = imports.some(
    ({ name, rest }) =>
      (name.endsWith('.delay') && name !== DELAY) ||
      (name === DELAY && /\bas\b/u.test(rest)) ||
      /\bas\s+delay\b/u.test(rest),
  );
  const own = /\b(?:fun|val|var)\s+(?:[\w.<>]+\.)?delay\b|[(,]\s*delay\s*:/u.test(code);
  return coroutines && !foreign && !own;
}

export function delayImport({ code }: ScannedKotlin): DelayImport {
  const imports = importLines(code);
  if (!addable(code, imports)) {
    return { usable: false };
  }
  const present = imports.some(({ name, rest }) => name === DELAY && /^(?:\s*;)?\s*$/u.test(rest));
  const wildcard = imports.some(({ name }) => name === `${COROUTINES}*`);
  if (present || wildcard) {
    return { usable: true, edits: [] };
  }
  const later = imports.find(({ name }) => name > DELAY);
  const last = largest(imports.map(({ end }) => end));
  const edit =
    later === undefined
      ? { start: last, end: last, text: `\nimport ${DELAY}` }
      : { start: later.start, end: later.start, text: `import ${DELAY}\n` };
  return { usable: true, edits: [edit] };
}
