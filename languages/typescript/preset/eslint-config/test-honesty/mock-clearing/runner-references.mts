import { readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { childrenOf, typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { firstCaptures } from '../../../../../../shared/values/text/captures.mts';
import { readStamped } from '../../../modules/stamped-file-cache.mts';
import { commentFree } from './comment-free.mts';
import type { StampedEntry } from '../../../modules/typed/module-types.mts';

const SOURCE_KEY = new RegExp(
  [
    'alias',
    '^(?:dir|root|roots|rootDir|rootDirs|include|includeSource|exclude|entry|coverage)$',
    '^(?:collectCoverageFrom|moduleNameMapper|modulePaths|moduleDirectories|testMatch)$',
  ].join('|'),
  'iu',
);
export const MANIFEST = 'package.json';
const PATH_STRING = /^(?:<rootDir>\/)?([^\s]+\.[cm]?[jt]sx?|\.{1,2}\/[^\s.]+)$/u;

const QUOTED = /(?=['"`]([^'"`\n]+)['"`])/gu;
export const SPECIFIERS = /(?:\bfrom\s+|\brequire\(\s*|\bimport\(\s*)['"]([^'"]+)['"]/gu;

const ts = typescriptApi();

export type RunnerReferences = {
  readonly text: string;
  readonly code: () => string;
  readonly specifiers: readonly string[];
  readonly paths: readonly string[];
};

function namesSources(node: TypeScript.Node): boolean {
  const named = ts.isPropertyAssignment(node) || ts.isVariableDeclaration(node);
  return (
    named &&
    (ts.isIdentifier(node.name) || ts.isStringLiteral(node.name)) &&
    SOURCE_KEY.test(node.name.text)
  );
}

function mayNamePaths(text: string, specifiers: readonly string[]): boolean {
  const followed = new Set(specifiers.filter((specifier) => specifier.startsWith('.')));
  return firstCaptures(text, QUOTED).some(
    (value) => !followed.has(value) && PATH_STRING.test(value),
  );
}

function isJestKey(node: TypeScript.Node): boolean {
  return (
    ts.isPropertyAssignment(node) && ts.isStringLiteral(node.name) && node.name.text === 'jest'
  );
}

function searchRoots(file: string, source: TypeScript.SourceFile): TypeScript.Node[] {
  if (path.basename(file) !== MANIFEST) {
    return [source];
  }
  const objects = source.statements.flatMap((statement) =>
    ts.isExpressionStatement(statement) && ts.isObjectLiteralExpression(statement.expression)
      ? [statement.expression]
      : [],
  );
  return objects.flatMap(({ properties }) => properties.filter(isJestKey));
}

function pathsIn(file: string, text: string): string[] {
  const nodes = searchRoots(file, ts.createSourceFile(file, text, ts.ScriptTarget.Latest));
  const paths: string[] = [];
  for (const node of nodes) {
    const value = ts.isStringLiteralLike(node) && !node.text.includes('\0') ? node.text : '';
    const found = PATH_STRING.exec(value)?.[1];
    if (found !== undefined) {
      paths.push(found);
    }
    for (const child of namesSources(node) ? [] : childrenOf(node)) {
      nodes.push(child);
    }
  }
  return paths;
}

function specifiersIn(text: string, code: () => string): string[] {
  const scanned = ts.preProcessFile(text, true, true).importedFiles.map((each) => each.fileName);
  const found = new Set(scanned);
  const missed = firstCaptures(text, SPECIFIERS).some((specifier) => !found.has(specifier));
  return [...new Set([...found, ...(missed ? firstCaptures(code(), SPECIFIERS) : [])])];
}

function once(read: () => string): () => string {
  let value: string | undefined;
  return () => (value ??= read());
}

function parsed(file: string): RunnerReferences {
  const text = readFileSync(file, 'utf8');
  const code = once(() => commentFree(file, text));
  const specifiers = specifiersIn(text, code);
  const paths = mayNamePaths(text, specifiers) ? pathsIn(file, text) : [];
  return { text, code, specifiers, paths };
}

const NOTHING: RunnerReferences = { text: '', code: () => '', specifiers: [], paths: [] };
const references = new Map<string, StampedEntry<RunnerReferences>>();

export function runnerReferences(file: string): RunnerReferences {
  return readStamped(references, file, parsed) ?? NOTHING;
}
