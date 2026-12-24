import path from 'node:path';
import { nearestManifest } from '../../../rules/dependencies/package-manifest.mts';

const VERSION = /^(\d+)\.(\d+)/u;

export function projectDependencies(filename: string): ReadonlySet<string> {
  const names = new Set<string>();
  const pending = new Set([path.dirname(filename)]);
  for (const directory of pending) {
    const manifest = nearestManifest(directory);
    if (manifest?.kind !== 'manifest') {
      continue;
    }
    for (const name of [...manifest.runtime, ...manifest.development]) {
      names.add(name);
    }
    pending.add(path.dirname(path.dirname(manifest.file)));
  }
  return names;
}

const TYPEORM_MINOR = 3;

export function isModernTypeorm(version: string | undefined): boolean {
  return isAtLeast(version, 0, TYPEORM_MINOR);
}

export function isAtLeast(version: string | undefined, major: number, minor: number): boolean {
  const match = VERSION.exec(version ?? '');
  if (match === null) {
    return false;
  }
  const found = Number(match[1]);
  return found > major || (found === major && Number(match[2]) >= minor);
}
