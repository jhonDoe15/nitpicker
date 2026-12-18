import { readFileSync } from 'node:fs';
import { findPackageJSON } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { lockedVersion } from './lockfile-versions.mts';

const MANIFEST = 'package.json';

type VersionSource = 'installed' | 'lockfile' | 'declared';

type DetectedVersion = {
  readonly name: string;
  readonly version: string;
  readonly source: VersionSource;
};

function readJson(file: string): unknown {
  try {
    return JSON.parse(readFileSync(file, 'utf8'));
  } catch {
    return { kind: 'unreadable-manifest' };
  }
}

function installedVersion(projectRoot: string, name: string): unknown {
  try {
    const manifest = pathToFileURL(path.join(projectRoot, MANIFEST)).href;
    const files = [findPackageJSON(name, manifest)].filter((file) => file !== undefined);
    return files.map((file) => fieldOf(readJson(file), 'version'))[0];
  } catch {
    return { kind: 'not-installed' };
  }
}

function declaredRange(projectRoot: string, name: string): string | undefined {
  const manifest = readJson(path.join(projectRoot, MANIFEST));
  const declared =
    fieldsOf(fieldOf(manifest, 'dependencies'))[name] ??
    fieldsOf(fieldOf(manifest, 'devDependencies'))[name];
  return typeof declared === 'string' && declared.trim() !== '' ? declared.trim() : undefined;
}

function admitsMajor(alternative: string, major: number): boolean {
  const bound = majorOf(alternative);
  if (bound === undefined) {
    return true;
  }
  return /^\s*>/u.test(alternative) ? major >= bound : major === bound;
}

function withinDeclaredMajors(major: number | undefined, declared: string | undefined): boolean {
  return (
    major === undefined ||
    declared === undefined ||
    declared.split('||').some((alternative) => admitsMajor(alternative, major))
  );
}

export function detectedVersion(projectRoot: string, name: string): DetectedVersion | undefined {
  const installed = installedVersion(projectRoot, name);
  if (typeof installed === 'string') {
    return { name, version: installed, source: 'installed' };
  }
  const declared = declaredRange(projectRoot, name);
  const locked = lockedVersion(projectRoot, name, declared);
  if (locked !== undefined && withinDeclaredMajors(majorOf(locked.version), declared)) {
    return { name, version: locked.version, source: 'lockfile' };
  }
  return declared === undefined ? undefined : { name, version: declared, source: 'declared' };
}

export function majorOf(version: string | undefined): number | undefined {
  const major = /\d+/u.exec(version ?? '');
  return major === null ? undefined : Number(major[0]);
}

export function lowestPeerMajor(projectRoot: string, name: string): number | undefined {
  const manifest = readJson(path.join(projectRoot, MANIFEST));
  const range = fieldsOf(fieldOf(manifest, 'peerDependencies'))[name];
  if (fieldOf(manifest, 'private') === true || typeof range !== 'string') {
    return undefined;
  }
  const majors = range
    .split('||')
    .map((alternative) => (/^\s*</u.test(alternative) ? undefined : majorOf(alternative)))
    .filter((major) => major !== undefined);
  return majors.reduce<number | undefined>(
    (lowest, major) => (lowest === undefined || major < lowest ? major : lowest),
    undefined,
  );
}

export function detectedMajor(projectRoot: string, name: string): number | undefined {
  return majorOf(detectedVersion(projectRoot, name)?.version);
}
