import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../../shared/filesystem.mts';
import { readOnce } from '../../../../../../shared/values/caching/frozen-reads.mts';
import { isPlainObject } from '../../../../../../shared/values/readers.mts';
import { parseJsonText } from '../../fixes/support/project/read-file.mts';

const DEPENDENCY_SECTIONS = [
  'dependencies',
  'devDependencies',
  'peerDependencies',
  'optionalDependencies',
];

type Manifest = { readonly file: string; readonly isReadable: boolean };

/** The nearest `package.json` that lists dependencies, unless it is one that holds no JSON object. */
export const nearestManifest = readOnce((directory: string): string | undefined => {
  for (const current of ancestorDirectories(directory)) {
    const manifest = manifestIn(current);
    if (manifest !== undefined) {
      return manifest.isReadable ? manifest.file : undefined;
    }
  }
  return undefined;
});

const manifestIn = readOnce(readManifest);

function readManifest(directory: string): Manifest | undefined {
  const file = path.join(directory, 'package.json');
  if (!existsSync(file)) {
    return undefined;
  }
  const listed = parsedObject(readFileSync(file, 'utf8'));
  if (listed === undefined) {
    return { file, isReadable: false };
  }
  return DEPENDENCY_SECTIONS.some((section) => Object.hasOwn(listed, section))
    ? { file, isReadable: true }
    : undefined;
}

function parsedObject(text: string): object | undefined {
  const parsed = parseJsonText(text);
  return parsed.kind === 'json' && isPlainObject(parsed.value) ? parsed.value : undefined;
}
