import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../shared/filesystem.mts';
import {
  libraryIn,
  parseRelease,
  rangeAnswer,
  versionsOf,
  type BehaviourAnswer,
  type BehaviourId,
} from '../../../../../shared/library-behaviours/library-behaviours.mts';
import {
  isWithinSpans,
  spansAnswer,
  type VersionSpan,
} from '../../../../../shared/library-behaviours/version-spans.mts';
import { readJson } from '../../../../../shared/values/json/json-read.mts';
import { fieldOf, optionalText } from '../../../../../shared/values/readers.mts';
import { lockRootOf, repositoryFolders } from '../lockfile-versions.mts';
import { lockedVersions, LOCKFILES } from './locked-copies.mts';
import { npmRangeSpans } from './npm-ranges.mts';

export type Wanted = {
  readonly library: string;
  readonly versions: string;
  readonly through?: string | undefined;
};

type Declared = { readonly folder: string; readonly range: string };

const UNKNOWN = 'unknown';
const MANIFEST = 'package.json';
const NODE_MODULES = 'node_modules';
const ALIAS = 'npm:';
const SECTIONS = ['dependencies', 'optionalDependencies', 'devDependencies', 'peerDependencies'];

function readManifest(folder: string): unknown {
  return readJson(path.join(folder, MANIFEST)).value;
}

function installedFolder(from: string, name: string): string | undefined {
  return ancestorDirectories(from)
    .map((folder) => path.join(folder, NODE_MODULES, name))
    .find((folder) => existsSync(path.join(folder, MANIFEST)));
}

function versionIn(installed: string, library: string): string {
  const manifest = readManifest(installed);
  const isRenamed = (fieldOf(manifest, 'name') ?? library) !== library;
  return isRenamed ? '' : (optionalText(fieldOf(manifest, 'version')) ?? '');
}

function installedVersion(
  folder: string,
  { library, through }: Wanted,
): readonly string[] | undefined {
  const client = through === undefined ? folder : installedFolder(folder, through);
  if (client === undefined) {
    return undefined;
  }
  const found = installedFolder(through === undefined ? client : realpathSync(client), library);
  if (found === undefined) {
    return through === undefined ? undefined : [];
  }
  return [versionIn(found, library)];
}

function declaredIn(folder: string, library: string): Declared[] {
  const manifest = readManifest(folder);
  return SECTIONS.map((section) => fieldOf(fieldOf(manifest, section), library))
    .filter((range) => typeof range === 'string')
    .slice(0, 1)
    .map((range) => ({ folder, range }));
}

function statedVersions(
  folder: string,
  library: string,
  declared: Declared | undefined,
): readonly string[] {
  const root = lockRootOf(declared?.folder ?? folder, LOCKFILES);
  if (root === undefined) {
    return [];
  }
  const project = declared && {
    importer: path.relative(root, declared.folder).split(path.sep).join('/'),
    range: declared.range,
  };
  return lockedVersions(root, { library, project });
}

function isInRange(version: string, spans: readonly VersionSpan[]): boolean {
  const release = parseRelease(version);
  return release !== undefined && isWithinSpans(release, spans);
}

export function declaresAnyOf(filename: string, libraries: readonly string[]): boolean {
  return repositoryFolders(path.dirname(filename)).some((folder) =>
    libraries.some((library) => declaredIn(folder, library).length > 0),
  );
}

function agreedAnswer(
  used: readonly string[],
  versions: string,
  spans: readonly VersionSpan[] | undefined,
): BehaviourAnswer {
  const behaviour = npmRangeSpans(versions);
  const fromRange = spans && behaviour ? spansAnswer(spans, behaviour) : UNKNOWN;
  const [first = fromRange, ...others] = used.map((version) => rangeAnswer(versions, version));
  const isAgreed = others.every((answer) => answer === first);
  const isExpected =
    first === fromRange ||
    spans === undefined ||
    used.every((version) => isInRange(version, spans));
  return isAgreed && isExpected ? first : UNKNOWN;
}

export function sourceAnswer(filename: string, wanted: Wanted): BehaviourAnswer {
  const { library, versions, through } = wanted;
  const folder = path.dirname(path.resolve(filename));
  const [found] =
    through === undefined
      ? repositoryFolders(folder).flatMap((current) => declaredIn(current, library))
      : [];
  const alias = `${ALIAS}${library}@`;
  if (found?.range.startsWith(ALIAS) === true && !found.range.startsWith(alias)) {
    return UNKNOWN;
  }
  const declared = found && { ...found, range: found.range.replace(alias, '') };
  const used = installedVersion(folder, wanted) ?? statedVersions(folder, library, declared);
  return agreedAnswer(used, versions, declared && npmRangeSpans(declared.range));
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
