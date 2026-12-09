import type TypeScript from 'typescript';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { selectTypeScriptApi } from '../../typescript-api/api-selection.mts';
import { isTypeScriptApi } from '../../../../shared/values/boundaries/typescript-guard.mts';
import {
  contextOf,
  isBuiltin,
  located,
  packageFacts,
  type ConfigContext,
  type Located,
} from './config-paths.mts';

type Tree = {
  config: string | undefined;
  modules: Set<string>;
  data: Set<string>;
  packages: Set<string>;
  outside: string[];
};
type Walk = { context: ConfigContext; tree: Tree; queue: string[] };
type Scanned = { modules: string[]; data: string[]; packages: string[] };
type ProjectFacts = {
  projectConfigMissing?: true;
  projectConfigFile?: string;
  projectConfigDigest?: string;
};

export const ESLINT_PROJECT_FILES = [
  'eslint.config.js',
  'eslint.config.mjs',
  'eslint.config.cjs',
  'eslint.config.ts',
  'eslint.config.mts',
  'eslint.config.cts',
];
const JSON_EXTENSION = '.json';
const MODULE_EXTENSIONS = ['.js', '.mjs', '.cjs', '.ts', '.mts', '.cts', JSON_EXTENSION];
const SCRIPT_SPECIFIER = /\.([cm]?)js$/u;
const LOCAL_SPECIFIER = /^\.\.?\//u;
const PATH_LITERAL = /^[\w@.\-/]+$/u;
const PATH_SEPARATOR = /[./]/u;
const UNTRACKED_DATA = /(?:^|\/)(?:package\.json|tsconfig[\w.-]*\.json)$/u;

export function loadTypeScriptApi(file: string): typeof TypeScript {
  const api: unknown = createRequire(import.meta.url)(file);
  if (!isTypeScriptApi(api)) {
    throw new TypeError('The selected TypeScript API does not load');
  }
  return api;
}

function typescript(): typeof TypeScript {
  return loadTypeScriptApi(selectTypeScriptApi().file);
}

export function projectEslintConfig(root: string): string | undefined {
  const context = contextOf(root);
  return ESLINT_PROJECT_FILES.find((name) => located(context, name).kind !== 'absent');
}

export function readEslintConfigFile(context: ConfigContext, relative: string): string {
  const full = path.resolve(context.root, relative);
  if (!full.startsWith(context.repository + path.sep)) {
    throw new Error(`${relative} is outside the repository`);
  }
  return readFileSync(full, 'utf8');
}

function moduleCandidates(relative: string): string[] {
  return [
    relative,
    relative.replace(SCRIPT_SPECIFIER, '.$1ts'),
    ...MODULE_EXTENSIONS.map((extension) => `${relative}${extension}`),
    ...MODULE_EXTENSIONS.map((extension) => `${relative}/index${extension}`),
  ];
}

function stringLiterals(ts: typeof TypeScript, file: string, text: string): string[] {
  const literals: string[] = [];
  function visit(node: TypeScript.Node): void {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
      literals.push(node.text);
    }
    ts.forEachChild(node, visit);
  }
  visit(ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true));
  return literals.filter(
    (literal) =>
      PATH_LITERAL.test(literal) && PATH_SEPARATOR.test(literal) && !literal.startsWith('/'),
  );
}

function scanned(file: string, full: string): Scanned {
  const text = readFileSync(full, 'utf8');
  if (path.posix.extname(file) === JSON_EXTENSION) {
    return { modules: [], data: [], packages: [] };
  }
  const ts = typescript();
  const specifiers = ts
    .preProcessFile(text, true, true)
    .importedFiles.map(({ fileName }) => fileName);
  const local = specifiers.filter((specifier) => LOCAL_SPECIFIER.test(specifier));
  const bare = specifiers.filter(
    (specifier) => !(LOCAL_SPECIFIER.test(specifier) || path.isAbsolute(specifier)),
  );
  return {
    modules: local.map((specifier) => path.posix.join(path.posix.dirname(file), specifier)),
    data: stringLiterals(ts, file, text).flatMap((literal) => [
      path.posix.join(path.posix.dirname(file), literal),
      path.posix.normalize(literal),
    ]),
    packages: bare.filter((specifier) => !isBuiltin(specifier)),
  };
}

function firstFound(
  context: ConfigContext,
  candidates: readonly string[],
): (Located & { candidate: string }) | undefined {
  const found = candidates.map((candidate) => ({ candidate, ...located(context, candidate) }));
  return found.find(({ kind }) => kind === 'file') ?? found.find(({ kind }) => kind === 'outside');
}

function unreachable(file: string, found: Located): string {
  return found.kind === 'outside'
    ? `${file} resolves to ${found.target}, outside the repository`
    : `${file} is a link to a missing file`;
}

function enqueue(walk: Walk, file: string): void {
  if (!(walk.tree.modules.has(file) || walk.queue.includes(file))) {
    walk.queue.push(file);
  }
}

function addImports(walk: Walk, file: string, modules: readonly string[]): void {
  for (const candidates of modules.map(moduleCandidates)) {
    const next = firstFound(walk.context, candidates);
    if (next?.kind === 'file') {
      enqueue(walk, next.candidate);
    }
    if (next?.kind === 'outside') {
      walk.tree.outside.push(`${file} imports ${next.candidate}, outside the repository`);
    }
  }
}

function addData(walk: Walk, data: readonly string[]): void {
  for (const literal of data.filter((candidate) => !UNTRACKED_DATA.test(candidate))) {
    if (located(walk.context, literal).kind === 'file') {
      walk.tree.data.add(literal);
    }
  }
}

function addPackages(walk: Walk, full: string, packages: readonly string[]): void {
  for (const facts of packages.map((specifier) => packageFacts(walk.context, full, specifier))) {
    if (facts.version !== undefined) {
      walk.tree.packages.add(facts.version);
    }
    for (const file of facts.workspace ?? []) {
      addWorkspaceFile(walk, file);
    }
  }
}

function addWorkspaceFile(walk: Walk, file: string): void {
  if (file.endsWith(JSON_EXTENSION)) {
    walk.tree.data.add(file);
  } else {
    enqueue(walk, file);
  }
}

function visit(walk: Walk, file: string): void {
  const found = located(walk.context, file);
  if (found.kind !== 'file') {
    walk.tree.outside.push(unreachable(file, found));
    return;
  }
  walk.tree.modules.add(file);
  const { modules, data, packages } = scanned(file, found.full);
  addImports(walk, file, modules);
  addData(walk, data);
  addPackages(walk, found.full, packages);
}

function eslintConfigTree(root: string): Tree {
  const config = projectEslintConfig(root);
  const tree: Tree = {
    config,
    modules: new Set(),
    data: new Set(),
    packages: new Set(),
    outside: [],
  };
  const walk = { context: contextOf(root), tree, queue: config === undefined ? [] : [config] };
  for (const file of walk.queue) {
    visit(walk, file);
  }
  return tree;
}

export function eslintConfigFiles(root: string): string[] {
  const tree = eslintConfigTree(root);
  if (tree.config === undefined) {
    return [];
  }
  const others = [...new Set([...tree.modules, ...tree.data])].filter(
    (file) => file !== tree.config,
  );
  return [tree.config, ...others.toSorted()];
}

export function eslintProjectFacts(root: string): ProjectFacts {
  const tree = eslintConfigTree(root);
  if (tree.config === undefined) {
    return { projectConfigMissing: true };
  }
  if (tree.outside.length > 0) {
    throw new Error(
      `The ESLint config cannot be layered: ${tree.outside.join('; ')}. Keep the config and the files it imports inside the repository.`,
    );
  }
  const hash = createHash('sha256');
  const context = contextOf(root);
  for (const file of eslintConfigFiles(root)) {
    hash.update(`${file}\0${readEslintConfigFile(context, file)}\0`);
  }
  for (const version of [...tree.packages].toSorted()) {
    hash.update(`package\0${version}\0`);
  }
  return { projectConfigFile: tree.config, projectConfigDigest: hash.digest('hex') };
}
