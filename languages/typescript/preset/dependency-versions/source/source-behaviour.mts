import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../shared/filesystem.mts';
import {
  libraryIn,
  rangeAnswer,
  versionsOf,
  type BehaviourAnswer,
  type BehaviourId,
} from '../../../../../shared/library-behaviours/library-behaviours.mts';
import {
  isWithinSpans,
  releaseOf,
  spansAnswer,
  type VersionSpan,
} from '../../../../../shared/library-behaviours/version-spans.mts';
import { fieldOf, optionalText } from '../../../../../shared/values/readers.mts';
import { lockedVersion } from '../lockfile-versions.mts';
import { lockedCopies, LOCKFILES } from './locked-copies.mts';
import { npmRangeSpans } from './npm-ranges.mts';

export type Wanted = {
  readonly library: string;
  readonly versions: string;
  readonly through?: string | undefined;
};

type Declared = { readonly folder: string; readonly range: string };

const MANIFEST = 'package.json';
const NODE_MODULES = 'node_modules';
const ALIAS = 'npm:';
const SECTIONS = ['dependencies', 'optionalDependencies', 'devDependencies', 'peerDependencies'];

function readManifest(folder: string): unknown {
  try {
    return JSON.parse(readFileSync(path.join(folder, MANIFEST), 'utf8'));
  } catch {
    return {};
  }
}

function installedFolder(from: string, name: string): string | undefined {
  return ancestorDirectories(from)
    .map((folder) => path.join(folder, NODE_MODULES, name))
    .find((folder) => existsSync(path.join(folder, MANIFEST)));
}

function installedAnswer(
  folder: string,
  { library, versions, through }: Wanted,
): BehaviourAnswer | undefined {
  const client = through === undefined ? folder : installedFolder(folder, through);
  if (client === undefined) {
    return undefined;
  }
  const found = installedFolder(through === undefined ? client : realpathSync(client), library);
  if (found === undefined) {
    return through === undefined ? undefined : 'unknown';
  }
  const manifest = readManifest(found);
  const renamed = (fieldOf(manifest, 'name') ?? library) !== library;
  return renamed ? 'unknown' : rangeAnswer(versions, optionalText(fieldOf(manifest, 'version')));
}

function searchedFolders(folder: string): string[] {
  const ancestors = ancestorDirectories(folder);
  const top = ancestors.findIndex((current) => existsSync(path.join(current, '.git')));
  return top === -1 ? ancestors : ancestors.slice(0, top + 1);
}

function declaredIn(folder: string, library: string): Declared[] {
  const manifest = readManifest(folder);
  return SECTIONS.map((section) => fieldOf(fieldOf(manifest, section), library))
    .filter((range) => typeof range === 'string')
    .slice(0, 1)
    .map((range) => ({ folder, range }));
}

function isLockRoot(folder: string): boolean {
  return (
    existsSync(path.join(folder, MANIFEST)) &&
    LOCKFILES.some((file) => existsSync(path.join(folder, file)))
  );
}

function lockedFor(
  folder: string,
  { library, through }: Wanted,
  declared: Declared | undefined,
): string[] {
  const own =
    declared === undefined || through !== undefined
      ? undefined
      : lockedVersion(declared.folder, library, declared.range);
  const root = searchedFolders(declared?.folder ?? folder).find(isLockRoot);
  if (own !== undefined) {
    return [own.version];
  }
  return root === undefined ? [] : lockedCopies(root, library);
}

function agreedAnswer(answers: readonly BehaviourAnswer[]): BehaviourAnswer {
  const [first = 'unknown'] = answers;
  return answers.every((answer) => answer === first) ? first : 'unknown';
}

function isWithin(version: string, spans: readonly VersionSpan[]): boolean {
  const core = /^\d+\.\d+\.\d+/u.exec(version)?.[0] ?? '';
  return core !== '' && isWithinSpans(releaseOf(core.split('.').map(Number)), spans);
}

function statedAnswer(folder: string, wanted: Wanted): BehaviourAnswer {
  const { library, versions, through } = wanted;
  const [found] =
    through === undefined
      ? searchedFolders(folder).flatMap((current) => declaredIn(current, library))
      : [];
  const alias = `${ALIAS}${library}@`;
  if (found?.range.startsWith(ALIAS) === true && !found.range.startsWith(alias)) {
    return 'unknown';
  }
  const declared = found && { ...found, range: found.range.replace(alias, '') };
  const spans = declared === undefined ? undefined : npmRangeSpans(declared.range);
  const fromRange =
    spans === undefined ? 'unknown' : spansAnswer(spans, npmRangeSpans(versions) ?? []);
  const locked = lockedFor(folder, wanted, declared);
  if (locked.length === 0) {
    return fromRange;
  }
  const fromLock = agreedAnswer(locked.map((version) => rangeAnswer(versions, version)));
  const fits = spans === undefined || locked.some((version) => isWithin(version, spans));
  return fits || fromLock === fromRange ? fromLock : 'unknown';
}

export function sourceAnswer(filename: string, wanted: Wanted): BehaviourAnswer {
  const folder = path.dirname(path.resolve(filename));
  return installedAnswer(folder, wanted) ?? statedAnswer(folder, wanted);
}

export function behaviourForSource(id: BehaviourId, filename: string): BehaviourAnswer {
  return sourceAnswer(filename, { library: libraryIn('npm', id), versions: versionsOf(id) });
}

export function behaviourForDependencyOf(
  client: string,
  id: BehaviourId,
  filename: string,
): BehaviourAnswer {
  const library = libraryIn('npm', id);
  return sourceAnswer(filename, { library, versions: versionsOf(id), through: client });
}
