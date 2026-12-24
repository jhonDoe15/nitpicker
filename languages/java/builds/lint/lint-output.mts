import { readFileSync } from 'node:fs';
import path from 'node:path';
import { numberOr, textOf } from '../../../../shared/values/readers.mts';
import { isFile } from '../../../../shared/filesystem.mts';

const WARNING_HEAD_LINES = 3;
const WARNING = /^(.+\.java):\d+: warning: \[/u;
const CATEGORY = /^.+\.java:\d+: warning: \[([\w-]+)\]/u;
const SOURCE_HEADER = /^.+?\.java(?=:\d+: )/gmu;
const WARNING_COUNT = /^\d+ warnings?$/mu;
const LINT_DIAGNOSTIC = /^.+\.java:\d+: [^:]+: \[\w+\]/u;
const PRINTED_WARNING = /^(?:.+\.java:\d+: )?warning: /mu;
const BLOCK_END = /^\d+ warnings?$|^Note: /u;
const INDENTED = /^\s/u;
const ANNOTATION = /^@\s*([\w.]+)/u;
const LOMBOK_IMPORT = /^\s*import\s+(lombok(?:\.\w+)*)\.(\w+|\*)\s*;/gmu;
const OTHER_IMPORT = /^\s*import\s+(?!lombok\.)[\w.]+\.(\w+)\s*;/gmu;
const LOMBOK_PACKAGE = 'lombok.';

type Imports = {
  readonly explicit: ReadonlySet<string>;
  readonly wildcard: boolean;
  readonly other: ReadonlySet<string>;
};
type ImportsOf = (file: string) => Imports;
type Relocation = { readonly staged: string; readonly from: string; readonly to: string };

function blocks(log: string): string[][] {
  const found: string[][] = [];
  for (const line of log.split(/(?<=\n)/u)) {
    const isStart = WARNING.test(line) || BLOCK_END.test(line.trimEnd());
    if (isStart || found.length === 0) {
      found.push([line]);
    } else {
      found.at(-1)?.push(line);
    }
  }
  return found;
}

function importedNames(text: string): Imports {
  const lombok = [...text.matchAll(LOMBOK_IMPORT)].map(([, , name = '']) => name);
  const other = new Set([...text.matchAll(OTHER_IMPORT)].map(([, name = '']) => name));
  return { explicit: new Set(lombok), wildcard: lombok.includes('*'), other };
}

function isLombokName(name: string, imports: Imports): boolean {
  if (name.startsWith(LOMBOK_PACKAGE)) {
    return true;
  }
  const simple = textOf(name.split('.')[0]);
  return imports.explicit.has(simple) || (imports.wildcard && !imports.other.has(simple));
}

function lombokAnnotationAt(block: readonly string[], importsOf: ImportsOf): boolean {
  const [header = '', source = '', caret = ''] = block;
  const column = caret.indexOf('^');
  const annotation = column < 0 ? undefined : ANNOTATION.exec(source.slice(column));
  return (
    annotation?.[1] !== undefined &&
    isLombokName(annotation[1], importsOf(textOf(WARNING.exec(header)?.[1])))
  );
}

function importReader(): ImportsOf {
  const known = new Map<string, Imports>();
  return (file) => {
    const cached = known.get(file);
    if (cached !== undefined) {
      return cached;
    }
    const read = importedNames(isFile(file) ? readFileSync(file, 'latin1') : '');
    known.set(file, read);
    return read;
  };
}

function posixPath(file: string): string {
  return file.replaceAll('\\', '/');
}

export function relocated(log: string, { staged, from, to }: Relocation): string {
  const fromPrefix = `${posixPath(path.join(staged, from))}/`;
  const target = to === '' ? '' : `${to}/`;
  return log
    .replaceAll(SOURCE_HEADER, (file: string) => {
      const posix = posixPath(file);
      return posix.startsWith(fromPrefix) ? target + posix.slice(fromPrefix.length) : file;
    })
    .replaceAll(path.join(staged, from) + path.sep, () => target);
}

function keptWarnings(
  log: string,
  keeps: (file: string, block: readonly string[]) => boolean,
): string {
  const importsOf = importReader();
  const printed = new Set<string>();
  return blocks(log)
    .filter((block) => {
      const warning = WARNING.exec(textOf(block[0]));
      if (warning === null) {
        return true;
      }
      const text = block
        .filter((line, index) => index < WARNING_HEAD_LINES || INDENTED.test(line))
        .join('')
        .trimEnd();
      const repeated = printed.has(text);
      printed.add(text);
      const file = posixPath(textOf(warning[1]));
      return !repeated && keeps(file, block) && !lombokAnnotationAt(block, importsOf);
    })
    .flat()
    .join('');
}

export function lintedWarnings(log: string, context: Relocation): string {
  const stagedPrefix = `${posixPath(context.staged)}/`;
  return relocated(
    keptWarnings(log, (file) => file.startsWith(stagedPrefix)),
    context,
  );
}

export function capturedWarnings(
  log: string,
  { sources, categories }: { sources: readonly string[]; categories: ReadonlySet<string> },
): string {
  const order = new Map(sources.map((file, index) => [file, index]));
  const kept = keptWarnings(log, (file, block) => {
    const category = CATEGORY.exec(textOf(block[0]))?.[1];
    return order.has(file) && category !== undefined && categories.has(category);
  });
  function fileOf(block: readonly string[]): number {
    return numberOr(order.get(posixPath(textOf(WARNING.exec(textOf(block[0]))?.[1]))), 0);
  }
  return blocks(kept)
    .filter((block) => WARNING.test(textOf(block[0])))
    .sort((left, right) => fileOf(left) - fileOf(right))
    .flat()
    .join('');
}

/** The log without one warning for each of the given header lines. */
export function withoutWarnings(log: string, headers: readonly string[]): string {
  if (headers.length === 0) {
    return log;
  }
  const left = [...headers];
  return blocks(log)
    .filter(([header = '']) => {
      const at = left.indexOf(header.trimEnd());
      if (at >= 0) {
        left.splice(at, 1);
      }
      return at < 0;
    })
    .flat()
    .join('');
}

export function hasUnreadWarnings(log: string): boolean {
  return (
    (WARNING_COUNT.test(log) && !PRINTED_WARNING.test(log)) ||
    log.split(/\r?\n/u).some((line) => LINT_DIAGNOSTIC.test(line) && !WARNING.test(line))
  );
}
