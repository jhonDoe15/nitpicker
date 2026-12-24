import { readFileSync } from 'node:fs';
import path from 'node:path';
import {
  behaviourAnswer,
  libraryIn,
  type BehaviourAnswer,
  type BehaviourId,
} from '../../../../shared/library-behaviours/library-behaviours.mts';
import { fieldOf, optionalText } from '../../../../shared/values/readers.mts';

const NODE_MODULES = '/node_modules/';

function versionIn(manifest: string): string | undefined {
  try {
    return optionalText(fieldOf(JSON.parse(readFileSync(manifest, 'utf8')), 'version'));
  } catch {
    return undefined;
  }
}

export function packageVersion(declarationFile: string, name: string): string | undefined {
  const normalized = declarationFile.replaceAll('\\', '/');
  const index = normalized.lastIndexOf(NODE_MODULES);
  if (index === -1) {
    return undefined;
  }
  const base = path.resolve(normalized.slice(0, index + NODE_MODULES.length));
  const folder = path.resolve(base, name);
  return folder.startsWith(`${base}${path.sep}`)
    ? versionIn(path.join(folder, 'package.json'))
    : undefined;
}

export function behaviourBesideDeclaration(
  id: BehaviourId,
  declarationFile: string,
): BehaviourAnswer {
  return behaviourAnswer(id, packageVersion(declarationFile, libraryIn('npm', id)));
}
