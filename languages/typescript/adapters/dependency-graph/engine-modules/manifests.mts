import { readFileSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../shared/filesystem.mts';
import {
  type Manifest,
  isManifest,
  normalizedManifest,
} from '../cruiser-hooks/merge-manifests.mts';

export type ManifestCache = {
  readonly single: Map<string, unknown>;
  readonly combined: Map<string, unknown>;
};

type Read = { readonly kind: 'parsed'; readonly value: unknown } | { readonly kind: 'malformed' };
type Joinable = { concat(...items: unknown[]): unknown[] };

export function manifestCache(): ManifestCache {
  return { single: new Map(), combined: new Map() };
}

function parsed(text: string): Read {
  try {
    return { kind: 'parsed', value: JSON.parse(text) };
  } catch {
    return { kind: 'malformed' };
  }
}

function packageText(
  directory: string,
): Read | { readonly kind: 'absent'; readonly error: unknown } {
  try {
    return parsed(readFileSync(path.join(directory, 'package.json'), 'utf8'));
  } catch (error) {
    return { kind: 'absent', error };
  }
}

function singleManifest(directory: string, cache: ManifestCache): unknown {
  if (cache.single.has(directory)) {
    return cache.single.get(directory);
  }

  const visited: string[] = [];
  let manifest: unknown;

  for (const current of ancestorDirectories(directory)) {
    if (cache.single.has(current)) {
      manifest = cache.single.get(current);
      break;
    }

    visited.push(current);
    const read = packageText(current);

    if (read.kind !== 'absent') {
      manifest = read.kind === 'parsed' ? read.value : undefined;
      break;
    }
  }

  for (const current of visited) {
    cache.single.set(current, manifest);
  }

  return manifest;
}

function packageIn(directory: string): unknown {
  const read = packageText(directory);

  return read.kind === 'parsed' ? read.value : {};
}

function renamedBundleKey(manifest: unknown): unknown {
  if (isManifest(manifest) && manifest['bundleDependencies']) {
    manifest['bundledDependencies'] = structuredClone(manifest['bundleDependencies']);
    Reflect.deleteProperty(manifest, 'bundleDependencies');
  }

  return manifest;
}

function interestingKeys(manifest: unknown): string[] {
  return Object.keys(isManifest(manifest) ? manifest : {}).filter(
    (key) => key.endsWith('ependencies') || key === 'workspaces' || key === 'imports',
  );
}

function fieldOrEmpty(manifest: unknown, key: string, empty: unknown): unknown {
  const value: unknown = isManifest(manifest) ? manifest[key] : undefined;

  return value ?? empty;
}

function isJoinable(value: unknown): value is Joinable {
  return typeof value === 'object' && value !== null && 'concat' in value;
}

function joined(near: unknown, far: unknown): unknown[] {
  if (!isJoinable(near)) {
    throw new TypeError('A manifest list field is not a list');
  }

  return [...new Set(near.concat(far))];
}

function mergedValue(key: string, closest: unknown, further: unknown): unknown {
  if (key.startsWith('bundle') || key === 'workspaces') {
    return joined(fieldOrEmpty(closest, key, []), fieldOrEmpty(further, key, []));
  }

  return { ...Object(fieldOrEmpty(further, key, {})), ...Object(fieldOrEmpty(closest, key, {})) };
}

export function mergedManifests(closest: unknown, further: unknown): Manifest {
  const near = renamedBundleKey(normalizedManifest(closest));
  const far = renamedBundleKey(normalizedManifest(further));
  const keys = [...new Set([...interestingKeys(near), ...interestingKeys(far)])];

  return Object.fromEntries(keys.map((key) => [key, mergedValue(key, near, far)]));
}

function upToBase(fileDirectory: string, baseDirectory: string): string[] {
  const directories = ancestorDirectories(fileDirectory);
  const at = directories.indexOf(baseDirectory);

  return [...directories.slice(0, at < 0 ? -1 : at), baseDirectory];
}

function isWithin(directory: string, baseDirectory: string): boolean {
  return directory === baseDirectory || directory.startsWith(`${baseDirectory}${path.sep}`);
}

function combinedManifest(fileDirectory: string, baseDirectory: string, cache: ManifestCache) {
  if (!isWithin(fileDirectory, baseDirectory) || baseDirectory.endsWith(path.sep)) {
    throw new Error(`Unusual baseDir passed to package reading function: '${baseDirectory}'`);
  }

  if (cache.combined.has(fileDirectory)) {
    return cache.combined.get(fileDirectory);
  }

  const merged = upToBase(fileDirectory, baseDirectory).reduce<Manifest>(
    (all, directory) => mergedManifests(all, packageIn(directory)),
    {},
  );

  const manifest = Object.keys(merged).length > 0 ? merged : undefined;
  cache.combined.set(fileDirectory, manifest);

  return manifest;
}

export function manifestFor(
  directories: { readonly fileDirectory: string; readonly baseDirectory: string },
  combined: unknown,
  cache: ManifestCache,
): unknown {
  const { fileDirectory, baseDirectory } = directories;

  return normalizedManifest(
    combined
      ? combinedManifest(fileDirectory, baseDirectory, cache)
      : singleManifest(fileDirectory, cache),
  );
}
