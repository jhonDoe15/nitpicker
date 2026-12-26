import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { byCodeUnits, listedProjectFiles } from '../../../../core/scope/mutation-scope.mts';
import { isMultiModule, repositoryChangeKey } from './affected/changed-files.mts';
import { isJvmProductionPath, isJvmTestPath } from './jvm-paths.mts';
import type { ChangedTests, ComparisonRoots } from './comparison-changes.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';

type ProductionIndex = {
  readonly root: string;
  readonly byName: Map<string, string[]>;
  readonly packages: Map<string, string>;
};
type Imports = {
  readonly types: Map<string, Set<string>>;
  readonly packages: Set<string>;
};
type TestedSources = { readonly sources: string[]; readonly capped: string[] };
type ChangedTestsRequest = {
  readonly touchedPaths: readonly string[];
  readonly headRoot: string;
  readonly mergeBaseSha?: string | undefined;
  readonly quick?: unknown;
};

export const MAX_TESTED_SOURCES = 10;
const JVM_FILES = ['*.java', '*.kt'];
const PACKAGE = /^\s*(?:@file:\S+\s+)*package\s+([\w.`]+)/mu;
const IMPORT =
  /^[ \t]*import[ \t]+(static[ \t]+)?([\w.`]+?)(\.\*)?(?:[ \t]+as[ \t]+\w+)?[ \t]*(?:;[ \t]*)?$/gmu;
const NOT_CODE =
  /\/\*[\s\S]*?\*\/|\/\/[^\n]*|"""[\s\S]*?"""|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'/gu;
const HEADER_LINE = /^\s*(?:package|import)\s[^\n]*$/gmu;
const IDENTIFIER = /[A-Za-z_$][\w$]*/gu;
const TEST_AFFIXES = /^Test(?=[A-Z])|(?:Tests?|IT|ITCase|Specs?)$/gu;

function readText(root: string, file: string): string | undefined {
  try {
    return readFileSync(insideFolder(root, file, 'Source file'), 'utf8').replace(/^\uFEFF/u, '');
  } catch (error) {
    if (fieldOf(error, 'code') === 'ENOENT') {
      return undefined;
    }
    throw error;
  }
}

function packageOf(text: string): string {
  return PACKAGE.exec(text)?.[1]?.replaceAll('`', '') ?? '';
}

function addType(types: Imports['types'], qualified: string): void {
  const dot = qualified.lastIndexOf('.');
  if (dot === -1) {
    return;
  }
  const owner = qualified.slice(0, dot);
  const names = types.get(owner) ?? new Set<string>();
  types.set(owner, names.add(qualified.slice(dot + 1)));
}

function importsOf(text: string): Imports {
  const types: Imports['types'] = new Map();
  const packages = new Set<string>();
  for (const [, isStatic, rawName = '', wildcard] of text.matchAll(IMPORT)) {
    const name = rawName.replaceAll('`', '');
    const owner = name.slice(0, Math.max(0, name.lastIndexOf('.')));
    if (wildcard !== undefined && isStatic === undefined) {
      packages.add(name);
    }
    addType(types, name);
    addType(types, owner);
  }
  return { types, packages };
}

function namesInOrder(testPath: string, text: string): string[] {
  const code = text.replaceAll(NOT_CODE, ' ').replaceAll(HEADER_LINE, ' ');
  const own = path.posix.basename(testPath).replace(/\.\w+$/u, '');
  return [...new Set([own.replaceAll(TEST_AFFIXES, ''), ...(code.match(IDENTIFIER) ?? [])])];
}

function productionIndex(root: string): ProductionIndex {
  const files = textsOf(listedProjectFiles(root, JVM_FILES)).filter(isJvmProductionPath);
  const byName = Map.groupBy(files, (file) => path.posix.basename(file).replace(/\.\w+$/u, ''));
  return { root, byName, packages: new Map() };
}

function packageOfFile(index: ProductionIndex, file: string): string {
  const known = index.packages.get(file);
  if (known !== undefined) {
    return known;
  }
  const owner = packageOf(readText(index.root, file) ?? '');
  index.packages.set(file, owner);
  return owner;
}

function referencedSources(index: ProductionIndex, testPath: string): string[] {
  const text = readText(index.root, testPath);
  if (text === undefined) {
    return [];
  }
  const own = packageOf(text);
  const { types, packages } = importsOf(text);
  return namesInOrder(testPath, text).flatMap((name) =>
    (index.byName.get(name) ?? []).filter((file) => {
      const owner = packageOfFile(index, file);
      return owner === own || packages.has(owner) || types.get(owner)?.has(name) === true;
    }),
  );
}

function reachedFrom(root: string, tests: readonly string[]): string[] {
  if (tests.length === 0) {
    return [];
  }
  const index = productionIndex(root);
  return tests.toSorted(byCodeUnits).flatMap((test) => referencedSources(index, test));
}

export function testedSources(tests: ChangedTests, roots: ComparisonRoots): TestedSources {
  const reached = [
    ...new Set([...reachedFrom(roots.head, tests.head), ...reachedFrom(roots.base, tests.base)]),
  ];
  return {
    sources: reached.slice(0, MAX_TESTED_SOURCES),
    capped: reached.slice(MAX_TESTED_SOURCES),
  };
}

function contentDigest(root: string, file: string): string {
  const full = insideFolder(root, file, 'Test file');
  return existsSync(full)
    ? createHash('sha256').update(readFileSync(full)).digest('hex')
    : 'absent';
}

export function changedTestsKey({
  touchedPaths,
  headRoot,
  mergeBaseSha,
  quick,
}: ChangedTestsRequest): string | undefined {
  const scope = isMultiModule(headRoot) ? repositoryChangeKey(headRoot, mergeBaseSha) : undefined;
  const tests = touchedPaths.filter(isJvmTestPath).toSorted(byCodeUnits);
  if (quick === true || (scope !== undefined && touchedPaths.length === 0)) {
    return undefined;
  }
  const digests = tests.map((file): [string, string] => [file, contentDigest(headRoot, file)]);
  const onHead = digests.filter(([, digest]) => digest !== 'absent').map(([file]) => file);
  return JSON.stringify({ tests: digests, reached: reachedFrom(headRoot, onHead), scope });
}
