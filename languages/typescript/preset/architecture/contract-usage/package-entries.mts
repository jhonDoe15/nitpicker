import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { ancestorDirectories as untypedAncestorDirectories } from '../../../../../shared/filesystem.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';

type Exported = { readonly file: string; readonly name: string };

const ts = typescriptApi();
const ancestorDirectories: (directory: string) => string[] = untypedAncestorDirectories;

const ENTRY_FIELDS = ['exports', 'main', 'module', 'types', 'typings', 'bin'];
const SOURCE_EXTENSIONS = ['.ts', '.tsx', '.mts', '.cts', '.d.ts', '.d.mts'];
const BUILD_FOLDER = /^(?:\.\/)?(?:dist|lib|build|out)\//u;
const SCRIPT_EXTENSION = /\.(?:[cm]?js|jsx|d\.[cm]?ts|[cm]?ts|tsx)$/u;
const MAX_FILES = 2000;
const packages = new Map<string, ReadonlySet<string> | undefined>();

function readText(file: string): string {
  try {
    return readFileSync(file, 'utf8');
  } catch {
    return '';
  }
}

function readManifest(file: string): unknown {
  try {
    return parseJson(readFileSync(file, 'utf8'));
  } catch (error) {
    return { kind: 'unreadable-manifest', reason: String(error) };
  }
}

function entryTargets(value: unknown): string[] {
  if (typeof value === 'string') {
    return [value];
  }
  if (Array.isArray(value)) {
    return value.flatMap(entryTargets);
  }
  return typeof value === 'object' && value !== null
    ? Object.values(value).flatMap(entryTargets)
    : [];
}

function sourceCandidates(target: string): string[] {
  const stem = target.replace(SCRIPT_EXTENSION, '');
  return SOURCE_EXTENSIONS.flatMap((extension) => [
    `${stem}${extension}`,
    path.join(stem, `index${extension}`),
  ]);
}

function entrySource(directory: string, entry: string): string | undefined {
  const relative = path.posix.normalize(entry.replaceAll('\\', '/'));
  const built = BUILD_FOLDER.exec(relative);
  const stems = built === null ? [relative] : [relative, relative.replace(BUILD_FOLDER, 'src/')];
  return stems
    .map((stem) => resolvedSource(path.resolve(directory, stem)))
    .find((source) => source !== undefined);
}

function resolvedSource(target: string): string | undefined {
  return sourceCandidates(target).find((candidate) => existsSync(candidate));
}

function moduleText(statement: TypeScript.Statement): string | undefined {
  return ts.isExportDeclaration(statement) &&
    statement.moduleSpecifier !== undefined &&
    ts.isStringLiteral(statement.moduleSpecifier)
    ? statement.moduleSpecifier.text
    : undefined;
}

function reExports(
  statement: TypeScript.ExportDeclaration,
  wanted: string,
  target: string,
): Exported[] {
  const clause = statement.exportClause;
  if (clause === undefined) {
    return [{ file: target, name: wanted }];
  }
  if (!ts.isNamedExports(clause)) {
    return wanted === '*' || wanted === clause.name.text ? [{ file: target, name: '*' }] : [];
  }
  return clause.elements
    .filter((element) => wanted === '*' || element.name.text === wanted)
    .map((element) => ({ file: target, name: (element.propertyName ?? element.name).text }));
}

function exportedFrom(file: string, wanted: string): Exported[] {
  const source = ts.createSourceFile(
    file,
    readFileSync(file, 'utf8'),
    ts.ScriptTarget.Latest,
    false,
  );
  return source.statements.flatMap((statement) => {
    const specifier = moduleText(statement);
    const target =
      specifier?.startsWith('.') === true
        ? resolvedSource(path.resolve(path.dirname(file), specifier))
        : undefined;
    return ts.isExportDeclaration(statement) && target !== undefined
      ? reExports(statement, wanted, target)
      : [];
  });
}

function publicNames(entries: readonly string[]): ReadonlySet<string> {
  const pending: Exported[] = entries.map((file) => ({ file, name: '*' }));
  const seen = new Set<string>();
  for (const { file, name } of pending) {
    const key = `${file}\0${name}`;
    if (seen.has(key) || seen.size > MAX_FILES) {
      continue;
    }
    seen.add(key);
    pending.push(...exportedFrom(file, name));
  }
  return seen;
}

function packageEntries(directory: string): ReadonlySet<string> | undefined {
  if (packages.has(directory)) {
    return packages.get(directory);
  }
  const manifest = readManifest(path.join(directory, 'package.json'));
  const entries =
    fieldOf(manifest, 'private') === true
      ? []
      : ENTRY_FIELDS.flatMap((field) => entryTargets(fieldOf(manifest, field)));
  const sources = [...new Set(entries.flatMap((entry) => entrySource(directory, entry) ?? []))];
  const names = sources.length === 0 ? undefined : publicNames(sources);
  packages.set(directory, names);
  return names;
}

export function isPackageApi(file: string, contract: string): boolean {
  const directory = ancestorDirectories(path.dirname(file)).find((candidate) =>
    existsSync(path.join(candidate, 'package.json')),
  );
  const names = directory === undefined ? undefined : packageEntries(directory);
  return names !== undefined && (names.has(`${file}\0*`) || names.has(`${file}\0${contract}`));
}

export function withoutPackageApi<
  Item extends { readonly file: string; readonly contract: string },
>(findings: readonly Item[], sourceRoot: string): Item[] {
  return findings.filter(
    (item) => !isPackageApi(path.resolve(sourceRoot, item.file), item.contract),
  );
}
