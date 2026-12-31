import { existsSync } from 'node:fs';
import path from 'node:path';
import { specifiersOf } from '../modules/production-imports.mts';
import { readJsonc } from '../modules/tsconfig-files.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { entryTargets, sourceCandidates } from '../modules/package-targets/entry-targets.mts';
import { projectImports, projectSources } from './cruise.mts';
import type { DependencyGraph, GraphImport } from './graph-types.mts';

type PackageFields = Readonly<Record<string, unknown>>;
type WorkspacePackage = { readonly folder: string; readonly fields: PackageFields };
type WorkspaceImport = { readonly from: string } & (
  { readonly to: string } | { readonly package: string }
);

function ancestors(file: string): string[] {
  const parts = path.posix.dirname(file).split('/');
  const folders = parts.map((_, index) => parts.slice(0, parts.length - index).join('/'));
  return [...folders.filter((folder) => folder !== '.'), '.'];
}

function workspacePackages(
  projectRoot: string,
  sources: readonly string[],
): Map<string, WorkspacePackage> {
  const folders = new Set(sources.flatMap(ancestors));
  const packages = new Map<string, WorkspacePackage>();
  for (const folder of folders) {
    const manifest = path.join(projectRoot, folder, 'package.json');
    const fields = existsSync(manifest) ? readJsonc(manifest) : undefined;
    const name = fieldOf(fields, 'name');
    if (typeof name === 'string' && !packages.has(name)) {
      packages.set(name, { folder, fields: fieldsOf(fields) });
    }
  }
  return packages;
}

function packageNameOf(specifier: string): string | undefined {
  if (specifier.startsWith('.') || specifier.startsWith('/') || specifier.includes(':')) {
    return undefined;
  }
  const parts = specifier.split('/');
  return parts.slice(0, specifier.startsWith('@') ? 2 : 1).join('/');
}

function workspaceTarget(
  entry: WorkspacePackage,
  subpath: string,
  isSource: (file: string) => boolean,
): { readonly to: string } | { readonly package: string } {
  for (const target of entryTargets(entry.fields, subpath)) {
    const found = sourceCandidates(target)
      .map((candidate) => path.posix.normalize(path.posix.join(entry.folder, candidate)))
      .find(isSource);
    if (found !== undefined) {
      return { to: found };
    }
  }
  return { package: entry.folder };
}

function workspaceImports(projectRoot: string, sources: readonly string[]): WorkspaceImport[] {
  const sourceSet = new Set(sources);
  function isSource(file: string): boolean {
    return sourceSet.has(file);
  }
  const packages = workspacePackages(projectRoot, sources);
  if (packages.size === 0) {
    return [];
  }
  return sources.flatMap((from) =>
    specifiersOf(path.join(projectRoot, from)).flatMap((specifier) => {
      const name = packageNameOf(specifier);
      const entry = name === undefined ? undefined : packages.get(name);
      return entry === undefined || name === undefined
        ? []
        : [{ from, ...workspaceTarget(entry, specifier.slice(name.length + 1), isSource) }];
    }),
  );
}

export function graphImports(
  graph: DependencyGraph,
  { isSourceFile, projectRoot }: { isSourceFile: (file: string) => boolean; projectRoot: string },
): (GraphImport | WorkspaceImport)[] {
  return [
    ...projectImports(graph, isSourceFile),
    ...workspaceImports(projectRoot, projectSources(graph, isSourceFile)),
  ];
}
