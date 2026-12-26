import { withoutSnapshotRoot } from '../../../../../core/diff/snapshot-root/snapshot-root.mts';
import { compileErrorsIn } from '../../../builds/compile-errors/compiler-output.mts';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { headOf } from '../../../../../shared/messages/cut/head-of.mts';
import { present } from '../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

type Section = { readonly name: string; readonly lines: string[] };
type ChainEntry = { readonly depth: number; readonly text: string };

const TOOL_NOISE = [
  /Picked up (?:JAVA_TOOL_OPTIONS|_JAVA_OPTIONS|JDK_JAVA_OPTIONS):/u,
  /PIT >> INFO\b/u,
  /^\[ant:checkstyle\] /u,
  /^SLF4J\(W\): /u,
];
const GRADLE_DOCS =
  /please refer to https:\/\/docs\.gradle\.org|^BUILD FAILED in |^> Get more help at/u;
const FAILURE_START = /^(?:FAILURE: |\* What went wrong:)/u;
const SECTION = /^\* (?<name>[A-Z][\w ]*):$/u;
const CHAIN = /^(?<indent>\s*)> (?<text>.+)$/u;
const CAUSE = /^\s*Caused by:/u;
const TRACE_LINE =
  /^\s+(?:at |\.\.\. \d+ more)|^\s*(?:Caused by|Suppressed):|^[\w$.]+(?:Exception|Error|Throwable)\b/u;
const WARNING = /\bWARN(?:ING)?\b/u;
const RATE_LIMITED = /\bstatus code 429\b|\bToo Many Requests\b/u;
const OWN_INIT_SCRIPT = /nitpicker\.init\.gradle\b/u;
const MAX_LINES = 12;
const MAX_LINE_LENGTH = 300;

export function withoutToolNoise(text: string): string {
  return text
    .split(/\r?\n/u)
    .filter((line) => !TOOL_NOISE.some((noise) => noise.test(line)))
    .join('\n')
    .trim();
}

function sections(lines: readonly string[]): Section[] {
  const found: Section[] = [];
  let current: Section | undefined;
  for (const line of lines) {
    const name = SECTION.exec(line)?.groups?.['name'];
    if (name !== undefined) {
      current = { name, lines: [] };
      found.push(current);
    } else if (current !== undefined && !GRADLE_DOCS.test(line) && line.trim() !== '') {
      current.lines.push(line);
    }
  }
  return found;
}

function chainEntries(lines: readonly string[]): ChainEntry[] {
  return lines.flatMap((line) => {
    const groups = CHAIN.exec(line)?.groups;
    if (groups !== undefined) {
      return [{ depth: present(groups['indent']).length, text: present(groups['text']).trim() }];
    }
    return /^\s/u.test(line) ? [] : [{ depth: -1, text: line.trim() }];
  });
}

function isLeaf(entries: readonly ChainEntry[], index: number): boolean {
  const entry = entries[index];
  const next = entries[index + 1];
  return (
    entry !== undefined && entry.depth >= 0 && !(next !== undefined && next.depth > entry.depth)
  );
}

function causeOf(lines: readonly string[]): string[] {
  const entries = chainEntries(lines);
  if (entries.every(({ depth }) => depth < 0)) {
    return entries.map(({ text }) => text);
  }
  return entries.flatMap((entry, index) => {
    if (!isLeaf(entries, index)) {
      return [];
    }
    const parent = entries.slice(0, index).findLast(({ depth }) => depth < entry.depth);
    return [...(parent === undefined ? [] : [parent.text]), `> ${entry.text}`];
  });
}

function failureLines(lines: readonly string[]): string[] {
  return sections(lines).flatMap(({ name, lines: body }) => {
    if (name === 'Where') {
      return body.some((line) => OWN_INIT_SCRIPT.test(line)) ? [] : body.map((line) => line.trim());
    }
    return name === 'What went wrong' ? causeOf(body) : [];
  });
}

function compilerLines(text: string, projectRoot: string): string[] {
  return listOf(compileErrorsIn(text, projectRoot)).map(
    (error) =>
      `${textOf(fieldOf(error, 'path'))}:${String(fieldOf(error, 'line'))}: error: ${textOf(fieldOf(error, 'message'))}`,
  );
}

function withoutProjectRoot(line: string, projectRoot: string): string {
  return textOf(withoutSnapshotRoot(line, { projectRoot, snapshot: '.' }));
}

function fitted(lines: readonly string[], projectRoot: string): string[] {
  return [...new Set(lines.map((line) => withoutProjectRoot(line, projectRoot)))]
    .slice(0, MAX_LINES)
    .map((line) => (line.length > MAX_LINE_LENGTH ? `${headOf(line, MAX_LINE_LENGTH)}…` : line));
}

function isWarningTrace(lines: readonly string[], index: number): boolean {
  const owner = lines.slice(0, index).findLast((line) => !TRACE_LINE.test(line));
  return WARNING.test(owner ?? '');
}

function failureCauses(lines: readonly string[]): string[] {
  return lines.flatMap((line, index) =>
    CAUSE.test(line) && !isWarningTrace(lines, index) ? [line.trim()] : [],
  );
}

export function isRateLimited(text: string): boolean {
  const lines = withoutToolNoise(text).split('\n');
  const start = lines.findIndex((line) => FAILURE_START.test(line));
  return start >= 0 && RATE_LIMITED.test(failureLines(lines.slice(start)).join('\n'));
}

export function condenseFailure(text: string, projectRoot: string): string {
  const lines = withoutToolNoise(text).split('\n');
  const start = lines.findIndex((line) => FAILURE_START.test(line));
  const before = start < 0 ? lines : lines.slice(0, start);
  const failure = start < 0 ? [] : failureLines(lines.slice(start));
  const causes = failureCauses(before);
  const kept = [...compilerLines(text, projectRoot), ...failure, ...causes];
  const tail = lines.filter((line) => line.trim() !== '' && !GRADLE_DOCS.test(line));
  return fitted(kept.length > 0 ? kept : tail.slice(-MAX_LINES), projectRoot).join('\n');
}
