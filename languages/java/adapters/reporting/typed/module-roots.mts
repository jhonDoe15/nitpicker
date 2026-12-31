import { realpathSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';
import type { JavaManifest } from '../../../builds/typed/java-manifest.mts';

export function lintedRoots(manifest: JavaManifest): string[] {
  return [
    ...new Set(
      ['sourceRoots', 'testSourceRoots'].flatMap((list) => textsOf(fieldOf(manifest, list))),
    ),
  ];
}

export function projectRoots(projectRoot: string): string[] {
  const roots = [path.resolve(projectRoot), realpathSync(projectRoot)];
  return [...new Set([...roots, realpathSync.native(projectRoot)])];
}
