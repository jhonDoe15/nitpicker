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
type PublicNames = ReadonlyMap<string, ReadonlySet<string>>;

function readManifest(file: string): unknown {
  try {
    return parseJson(readFileSync(file, 'utf8'));
  } catch (error) {
    return { kind: 'unreadable-manifest', reason: String(error) };
  }
}

function entryTargets(root: unknown): string[] {
  const targets: string[] = [];
  const pending: unknown[] = [root];
  for (const value of pending) {
    if (typeof value === 'string') {
      targets.push(value);
    } else if (Array.isArray(value)) {
      const items: unknown[] = value;
      for (const item of items) {
        pending.push(item);
      }
    } else if (typeof value === 'object' && value !== null) {
      const items: unknown[] = Object.values(value);
      for (const item of items) {
        pending.push(item);
      }
    }
  }
  return targets;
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
  const stems = built === null ? [relative] : [relative, `src/${relative.slice(built[0].length)}`];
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

function publicNames(entries: readonly string[]): PublicNames {
  const pending: Exported[] = entries.map((file) => ({ file, name: '*' }));
  const seen = new Map<string, Set<string>>();
  let count = 0;
  for (const { file, name } of pending) {
    const names = seen.get(file) ?? new Set<string>();
    if (names.has(name) || count > MAX_FILES) {
      continue;
    }
    names.add(name);
    seen.set(file, names);
    count += 1;
    for (const exported of exportedFrom(file, name)) {
      pending.push(exported);
    }
  }
  return seen;
}

function packageEntriesReader(): (directory: string) => PublicNames | undefined {
  const packages = new Map<string, PublicNames | undefined>();
  return (directory) => {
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
  };
}

function isPackageApi(
  file: string,
  contract: string,
  packageEntries: (directory: string) => PublicNames | undefined,
): boolean {
  const directory = ancestorDirectories(path.dirname(file)).find((candidate) =>
    existsSync(path.join(candidate, 'package.json')),
  );
  const names = directory === undefined ? undefined : packageEntries(directory)?.get(file);
  return names !== undefined && (names.has('*') || names.has(contract));
}

export function withoutPackageApi<
  Item extends { readonly file: string; readonly contract: string },
>(findings: readonly Item[], sourceRoot: string): Item[] {
  const packageEntries = packageEntriesReader();
  return findings.filter(
    (item) => !isPackageApi(path.resolve(sourceRoot, item.file), item.contract, packageEntries),
  );
}
