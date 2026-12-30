import path from 'node:path';
import { readFileSync, statSync } from 'node:fs';
import { checkoutModulePath } from './paths/checkout-module.mts';
import { memoized } from './values/caching/memoized.mts';
import { textOf } from './values/readers.mts';

const RELATIVE_SPECIFIER =
  /(?:\bfrom\s*|\bimport\s*\(\s*|^\s*import\s*)(['"])(\.{1,2}\/[^'"]+)\1/gmu;
const SCRIPT_FILE = /\.[cm]?[jt]sx?$/u;

const COMMENT = /\/\*[\s\S]*?\*\/|^[ \t]*\/\/[^\n]*/gmu;
const NON_NEWLINE = /[^\n]/gu;

function blankComments(text: string): string {
  return text.replaceAll(COMMENT, (match) => match.replaceAll(NON_NEWLINE, ' '));
}

type VisitedFile = { readonly contents: string; readonly imports: readonly string[] };
type Visit = (relativePath: string) => VisitedFile;

function isExistingFile(absolute: string): boolean {
  return statSync(absolute, { throwIfNoEntry: false })?.isFile() === true;
}

type ImportPlace = {
  readonly root: string;
  readonly isFile: (absolute: string) => boolean;
};

function filesImportedAt(
  relativePath: string,
  source: string,
  { root, isFile }: ImportPlace,
): string[] {
  return [...blankComments(source).matchAll(RELATIVE_SPECIFIER)]
    .map((match) => textOf(match[2]))
    .map((name) => path.resolve(root, path.dirname(relativePath), name.split(/[?#]/u, 1).join('')))
    .filter(isFile)
    .map((absolute) => path.relative(root, absolute).split(path.sep).join('/'))
    .filter((relative) => relative !== '..' && !relative.startsWith('../'));
}

export function importedFiles(relativePath: string, source: string, root: string): string[] {
  return filesImportedAt(relativePath, source, { root, isFile: isExistingFile });
}

function visitOf(root: string, stopAt: ReadonlySet<string>): Visit {
  const place = { root, isFile: memoized(isExistingFile) };
  return (relativePath) => {
    const contents = readFileSync(checkoutModulePath(path.join(root, relativePath)), 'utf8');
    const follows = SCRIPT_FILE.test(relativePath) && !stopAt.has(relativePath);
    return {
      contents,
      imports: follows ? filesImportedAt(relativePath, contents, place) : [],
    };
  };
}

function walk(relativePaths: Iterable<string>, visit: Visit): Map<string, string> {
  const files = new Map<string, string>();
  const pending = [...relativePaths];
  for (const relativePath of pending) {
    if (files.has(relativePath)) {
      continue;
    }
    const { contents, imports } = visit(relativePath);
    files.set(relativePath, contents);
    for (const imported of imports) {
      pending.push(imported);
    }
  }
  return files;
}

export function importClosure(
  relativePaths: Iterable<string>,
  root: string,
  { stopAt = new Set<string>() }: { readonly stopAt?: ReadonlySet<string> } = {},
): Map<string, string> {
  return walk(relativePaths, visitOf(root, stopAt));
}

export function unchangingImportClosure(
  root: string,
): (relativePaths: Iterable<string>) => Map<string, string> {
  const visited = new Map<string, VisitedFile>();
  const visit = visitOf(root, new Set());
  function remembered(relativePath: string): VisitedFile {
    const known = visited.get(relativePath);
    if (known !== undefined) {
      return known;
    }
    const file = visit(relativePath);
    visited.set(relativePath, file);
    return file;
  }
  return (relativePaths) => walk(relativePaths, remembered);
}
