import { readFileSync } from 'node:fs';
import path from 'node:path';
import { projectFilesUnder as projectFilesUnderUntyped } from '../../../../../shared/project-files/project-files.mts';
import type { OutlineType } from '../../../source/frames/java-members.mts';
import type { IndexRoots } from '../source-facts/source-index.mts';
import { bodyStart } from './java-type-names.mts';

const projectFilesUnder: (root: string) => string[] = projectFilesUnderUntyped;

/** Where a class is named by a class literal. */
export type Place = { readonly file: string; readonly at: number };

const CALL = /(?<![\w$])([A-Za-z_$][\w$]*)\s*\(|::\s*([A-Za-z_$][\w$]*)/gu;
const MADE = /\b(?:new|extends)\s+([\w$]+(?:\s*\.\s*[\w$]+)*)|([\w$]+)\s*::\s*new\b/gu;
const CLASS_LITERAL = /([\w$]+)\s*\.\s*class\b/gu;
const WORD = /[A-Za-z_$][\w$]*/gu;

/**
 * Each called or referenced name of a file, outside method headers, with its count. A method
 * reference counts as a call: it may be invoked anywhere, later.
 */
export function callsOf(clean: string, types: readonly OutlineType[]): Map<string, number> {
  const headers = types
    .flatMap((type) => type.members.filter((member) => member.kind === 'method'))
    .map((member) => ({ start: member.start, end: bodyStart(clean, member) }));
  const calls = new Map<string, number>();
  for (const match of clean.matchAll(CALL)) {
    const name = String(match[1] ?? match[2]);
    if (!headers.some(({ start, end }) => start <= match.index && match.index <= end)) {
      calls.set(name, (calls.get(name) ?? 0) + 1);
    }
  }
  return calls;
}

/**
 * The names a Java file constructs, extends or references as `Name::new`. The startup fact indexes
 * these once per run, like the calls, so whether a hook is reached is a lookup, not a scan.
 */
export function madeNames(clean: string): string[] {
  return [...clean.matchAll(MADE)].flatMap(([, chain, reference]) =>
    (chain ?? String(reference)).split('.').map((name) => name.trim()),
  );
}

/** Where each name is written as a class literal, `Name.class`, in the given Java files. */
export function classLiterals(
  files: readonly { readonly file: string; readonly clean: string }[],
): Map<string, Place[]> {
  const literals = new Map<string, Place[]>();
  for (const { file, clean } of files) {
    for (const match of clean.matchAll(CLASS_LITERAL)) {
      const name = String(match[1]);
      const places = literals.get(name) ?? [];
      places.push({ file, at: match.index });
      literals.set(name, places);
    }
  }
  return literals;
}

/** Every word of every source file under the roots that is not Java or `play.plugins`, read once. */
export function otherWords({ projectRoot, sourceRoots }: IndexRoots): Set<string> {
  const files = new Set(
    sourceRoots.flatMap((root) => projectFilesUnder(path.resolve(projectRoot, root))),
  );
  return new Set(
    [...files]
      .filter((file) => !file.endsWith('.java') && path.basename(file) !== 'play.plugins')
      .flatMap((file) => [...readFileSync(file, 'utf8').matchAll(WORD)].map(([word]) => word)),
  );
}
