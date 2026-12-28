import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { isPlainObject, textOf } from '../../../../shared/values/readers.mts';
import type { DependencyUnit } from '../../project-types.mts';
import { LOCAL_DEPENDENCY_SPECIFIER } from '../../../../shared/patterns/text-patterns.mts';

import { filesUnder, readBoundedText } from '../../../../shared/filesystem.mts';

const MAX_SCAN_BYTES = 8 * 1024 * 1024;

const DEPENDENCY_FIELDS = ['dependencies', 'peerDependencies', 'optionalDependencies'];
const ALIAS_SPECIFIER = /^npm:(?<name>@?[^@]+)/u;

function neededNames([name, specifier]: readonly [string, unknown]): string[] {
  const alias = ALIAS_SPECIFIER.exec(textOf(specifier))?.groups?.['name'];
  return alias === undefined ? [`npm:${name}`] : [`npm:${name}`, `npm:${alias}`];
}

function parsedManifest(file: string): { readonly value: unknown; readonly unreadable?: true } {
  try {
    return { value: JSON.parse(readFileSync(file, 'utf8')) };
  } catch {
    return { value: undefined, unreadable: true };
  }
}

function readManifest(directory: string): unknown {
  const file = path.join(directory, 'package.json');
  return existsSync(file) ? parsedManifest(file).value : undefined;
}

function declaredDependencies(manifest: Record<string, unknown>): [string, unknown][] {
  return DEPENDENCY_FIELDS.flatMap((field) => {
    const table = manifest[field];
    return isPlainObject(table) ? Object.entries(table) : [];
  });
}

function unusedNames(directory: string, names: readonly string[]): ReadonlySet<string> {
  const unused = new Set(names);
  let remaining = MAX_SCAN_BYTES;
  try {
    const files = filesUnder(directory, {
      includeLinks: true,
      skipDirectory: (_, entry) => entry.name === 'node_modules' || entry.name === '.git',
    });
    for (const file of files) {
      const relative = path.relative(directory, file);
      if (relative === 'package.json') {
        continue;
      }
      const text = readBoundedText(directory, relative, remaining);
      if (text === undefined) {
        return new Set();
      }
      remaining -= Buffer.byteLength(text);
      for (const name of unused) {
        if (text.includes(name)) {
          unused.delete(name);
        }
      }
    }
    return unused;
  } catch {
    return new Set();
  }
}

function developmentChecks(directory: string, manifest: Record<string, unknown>, names: string[]) {
  const { devDependencies, ...other } = manifest;
  const configuration = JSON.stringify(other);
  const candidates = names.filter((name) => !configuration.includes(name));
  let unused: ReadonlySet<string> | undefined;
  return new Map(
    candidates.map((name) => [
      `npm:${name}`,
      () => {
        unused ??= unusedNames(directory, candidates);
        return unused.has(name);
      },
    ]),
  );
}

export type WorkspaceUnit = DependencyUnit & {
  readonly directOnly?: ReadonlyMap<string, () => boolean>;
};

export function javascriptUnit(directory: string): WorkspaceUnit | undefined {
  const manifest = readManifest(directory);
  if (!isPlainObject(manifest)) {
    return undefined;
  }
  const dev = manifest['devDependencies'];
  const development = isPlainObject(dev) ? Object.entries(dev) : [];
  const dependencies = [...declaredDependencies(manifest), ...development];
  const candidates = development
    .filter(([, version]) => !ALIAS_SPECIFIER.test(textOf(version)))
    .map(([key]) => key);
  const name = manifest['name'];
  return {
    names: typeof name === 'string' ? [`npm:${name}`] : [],
    directOnly: developmentChecks(directory, manifest, candidates),
    needs: dependencies.flatMap(neededNames),
    folders: dependencies.flatMap(([, specifier]) => {
      const target = LOCAL_DEPENDENCY_SPECIFIER.exec(textOf(specifier))?.groups?.['target'];
      return target === undefined ? [] : [target];
    }),
  };
}

function readProjectJson(directory: string): unknown {
  const file = path.join(directory, 'project.json');
  return existsSync(file) ? parsedManifest(file).value : undefined;
}

export function nxUnit(directory: string): DependencyUnit | undefined {
  const project = readProjectJson(directory);
  if (!isPlainObject(project)) {
    return undefined;
  }
  const declared = project['name'];
  const name = typeof declared === 'string' ? declared : path.basename(directory);
  const listed = project['implicitDependencies'];
  const implicit: unknown[] = Array.isArray(listed) ? listed : [];
  return {
    names: [`nx:${name}`],
    needs: implicit
      .filter((dependency): dependency is string => typeof dependency === 'string')
      .filter((dependency) => !/[!*]/u.test(dependency))
      .map((dependency) => `nx:${dependency}`),
    folders: [],
  };
}
