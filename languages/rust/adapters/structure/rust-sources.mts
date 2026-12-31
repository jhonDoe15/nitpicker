import { readdirSync, readFileSync } from 'node:fs';
import {
  hasGeneratorHeader,
  hasGeneratorMarker,
} from '../../../../shared/conventions/generated/generator-marker.mts';
import { engineStepOutput, isListable } from '../../../../shared/engine/engine-files.mts';
import { isUnanswered } from '../../../../shared/engine/notices/notice-scope.mts';
import { containedPath } from '../../../../shared/paths/contained-path.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { RustSource } from '../rust-types.mts';

type Span = readonly [number, number];

const RUST_FILE = /\.rs$/u;
const GENERATED_FOLDER = /(?:^|\/)src\/generated\//u;
const SKIPPED_FOLDERS = new Set(['target', 'node_modules', '.git']);
const TEST_FOLDERS = new Set(['tests', 'benches']);
const TEST_FILE = /(?:^|_)tests?\.rs$/u;
const CFG_TEST = /^\s*#\[cfg\((?:all\()?test\b[^\]]*\)\]/u;
const ATTRIBUTE_OR_COMMENT = /^\s*(?:#\[|\/\/)/u;
const MODULE_OPEN = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{\s*(?:\/\/.*)?$/u;
const TEST_ATTRIBUTE = /^\s*#\[(?:(?:\w+::)*test|rstest)(?:\(.*\))?\]/u;
const FUNCTION_OPEN =
  /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+\w+/u;
const NEXT_ITEM = /^(?:#\[|pub[\s(]|(?:fn|mod|impl|struct|enum|trait|use|const|static|type)\s)/u;
const LEADING_ATTRIBUTE = /^\s*#\[[^\]]*\]\s*/u;
const CLOSING_BRACE = /^\}\s*(?:\/\/.*)?$/u;

function isTestPath(file: string): boolean {
  const parts = file.split('/');
  const name = file.slice(file.lastIndexOf('/') + 1);
  return parts.slice(0, -1).some((part) => TEST_FOLDERS.has(part)) || TEST_FILE.test(name);
}

function indentOf(line: string): string {
  return line.slice(0, line.length - line.trimStart().length);
}

function closingLine(lines: readonly string[], from: number, indent: string): number | undefined {
  for (const [offset, line] of lines.slice(from + 1).entries()) {
    const rest = line.startsWith(indent) ? line.slice(indent.length) : '';
    if (CLOSING_BRACE.test(rest)) {
      return from + 1 + offset;
    }
    if (NEXT_ITEM.test(rest)) {
      return undefined;
    }
  }
  return undefined;
}

type Attribute = { readonly index: number; readonly line: string };

function itemAfter(lines: readonly string[], attribute: Attribute): Attribute {
  const same = attribute.line.replace(LEADING_ATTRIBUTE, '');
  if (same.trim() !== '') {
    return { index: attribute.index, line: `${indentOf(attribute.line)}${same}` };
  }
  for (const [offset, line] of lines.slice(attribute.index + 1).entries()) {
    if (!ATTRIBUTE_OR_COMMENT.test(line)) {
      return { index: attribute.index + 1 + offset, line };
    }
  }
  return { index: lines.length, line: '' };
}

function spanAfter(
  lines: readonly string[],
  attribute: Attribute,
  opener: RegExp,
): Span | undefined {
  const { index: item, line } = itemAfter(lines, attribute);
  if (!opener.test(line)) {
    return undefined;
  }
  const end = closingLine(lines, item, indentOf(line));
  return end === undefined ? undefined : [attribute.index + 1, end + 1];
}

function inside(spans: readonly Span[], line: number): boolean {
  return spans.some(([start, end]) => line >= start && line <= end);
}

function openerAfter(line: string): RegExp | undefined {
  if (CFG_TEST.test(line)) {
    return MODULE_OPEN;
  }
  return TEST_ATTRIBUTE.test(line) ? FUNCTION_OPEN : undefined;
}

/** Line spans (1-based, inclusive) of `#[cfg(test)]` modules and `#[test]` functions. */
export function testSpans(text: string): Span[] {
  const lines = text.split(/\r?\n/u);
  const spans: Span[] = [];
  for (const [index, line] of lines.entries()) {
    if (inside(spans, index + 1)) {
      continue;
    }
    const opener = openerAfter(line);
    const span = opener === undefined ? undefined : spanAfter(lines, { index, line }, opener);
    if (span !== undefined) {
      spans.push(span);
    }
  }
  return spans;
}

export function isTestLine(source: Pick<RustSource, 'test' | 'testLines'>, line: number): boolean {
  return source.test || inside(source.testLines, line);
}

export function isGeneratedRust({ path: file, text }: Pick<RustSource, 'path' | 'text'>): boolean {
  return (
    GENERATED_FOLDER.test(file.replaceAll('\\', '/')) ||
    hasGeneratorMarker(text) ||
    hasGeneratorHeader(text)
  );
}

export function generatedRustPaths(
  sources: readonly Pick<RustSource, 'path' | 'text'>[],
): ReadonlySet<string> {
  return new Set(sources.filter(isGeneratedRust).map((source) => source.path));
}

function projectPath(projectRoot: string, relative: string): string {
  return containedPath(projectRoot, relative, {
    includeRoot: true,
    outside: (name) => `${name} is outside ${projectRoot}`,
  });
}

function childPath(folder: string, name: string): string {
  return folder === '' ? name : `${folder}/${name}`;
}

function rustFiles(projectRoot: string): string[] {
  const found: string[] = [];
  const folders = [''];
  for (const folder of folders) {
    for (const entry of readdirSync(projectPath(projectRoot, folder), { withFileTypes: true })) {
      const into = entry.isDirectory() && !SKIPPED_FOLDERS.has(entry.name) ? folders : undefined;
      const listed = entry.isFile() && RUST_FILE.test(entry.name) ? found : into;
      listed?.push(childPath(folder, entry.name));
    }
  }
  return found.toSorted();
}

const TEST_FILES_STEP = {
  step: 'rust-test-files',
  tool: 'structure',
  label: 'the Rust analyzer',
  unchecked: 'The search for Rust test modules declared in other files',
};

function declaredTests(
  projectRoot: string,
  paths: readonly string[],
  environment: Environment,
): ReadonlySet<string> {
  const files = paths
    .map((file) => ({ path: projectPath(projectRoot, file), display: file }))
    .filter(isListable);
  const declared = engineStepOutput(
    'rust-structure',
    { files, environment, flags: ['--test-files'], step: TEST_FILES_STEP },
    (out) => listOf(fieldOf(parseJson(readFileSync(out, 'utf8')), 'testFiles')).map(textOf),
  );
  return new Set(declared === undefined || isUnanswered(declared) ? [] : declared);
}

export function readRustSources(projectRoot: string, environment: Environment = {}): RustSource[] {
  const paths = rustFiles(projectRoot);
  const declared = declaredTests(projectRoot, paths, environment);
  return paths.map((file) => {
    const text = readFileSync(projectPath(projectRoot, file), 'utf8');
    const test = isTestPath(file) || declared.has(file);
    return { path: file, text, test, testLines: test ? [] : testSpans(text) };
  });
}
