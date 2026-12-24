import { readFileSync } from 'node:fs';
import path from 'node:path';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import { depthFirst } from '../../../../../shared/traversal.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { fieldOf, fieldsOf, listOf, optionalText } from '../../../../../shared/values/readers.mts';
import { yarnSpecifiers } from '../lockfile-versions.mts';
import { blockEnd, isContent, QUOTES, yamlValue } from '../yaml-lines.mts';

export type Asked = {
  readonly library: string;
  readonly project?: { readonly importer: string; readonly range: string } | undefined;
};

type Reader = (text: string, asked: Asked) => string[];

const NOT_A_RELEASE = '';
const PLAIN_RELEASE = /^['"]?(?<release>\d+\.\d+\.\d[^\s'":(_/]*)(?:['":(_/]|$)/u;
const DEPENDENCIES = 'dependencies';
const PNPM_SECTIONS = [DEPENDENCIES, 'devDependencies', 'optionalDependencies'];
const TRAILING_COMMA = /(?<text>"(?:[^"\\]|\\.)*")|,(?<end>\s*[\]}])/gu;

function plainRelease(version: string | undefined): string {
  return PLAIN_RELEASE.exec(version ?? '')?.groups?.['release'] ?? NOT_A_RELEASE;
}

function npmEntry(entry: unknown, library: string): string {
  const isRenamed = (fieldOf(entry, 'name') ?? library) !== library;
  return isRenamed ? NOT_A_RELEASE : plainRelease(optionalText(fieldOf(entry, 'version')));
}

function nestedVersions(lock: unknown, library: string): string[] {
  const owners = depthFirst(lock, (owner) => Object.values(fieldsOf(fieldOf(owner, DEPENDENCIES))));
  return [...owners]
    .map((owner) => fieldOf(fieldOf(owner, DEPENDENCIES), library))
    .filter((entry) => entry !== undefined)
    .map((entry) => npmEntry(entry, library));
}

function foldersUpTo(importer: string): string[] {
  const parts = importer === '' ? [] : importer.split('/');
  return [...parts.map((_, index) => `${parts.slice(0, parts.length - index).join('/')}/`), ''];
}

function packageLock(text: string, { library, project }: Asked): string[] {
  const lock: unknown = JSON.parse(text);
  const packages = fieldOf(lock, 'packages');
  const installed = `node_modules/${library}`;
  if (project === undefined) {
    return packages === undefined
      ? nestedVersions(lock, library)
      : Object.entries(fieldsOf(packages))
          .filter(([key]) => `/${key}`.endsWith(`/${installed}`))
          .map(([, entry]) => npmEntry(entry, library));
  }
  const { importer } = project;
  if (importer !== '' && fieldOf(packages, importer) === undefined) {
    return [];
  }
  const entries =
    packages === undefined
      ? [fieldOf(fieldOf(lock, DEPENDENCIES), library)]
      : foldersUpTo(importer).map((folder) => fieldOf(packages, `${folder}${installed}`));
  return entries
    .filter((entry) => entry !== undefined)
    .slice(0, 1)
    .map((entry) => npmEntry(entry, library));
}

function pnpmLock(text: string, { library, project }: Asked): string[] {
  const lines = text.split(/\r?\n/u);
  if (project === undefined) {
    const start = lines.indexOf('packages:') + 1;
    const packages = lines.slice(start, blockEnd(lines, { start, end: lines.length, indent: 0 }));
    const key = new RegExp(`^  ['"]?/?${escapeRegExp(library)}[@/](.*)$`, 'u');
    return packages.flatMap((line) => key.exec(line)?.slice(1).map(plainRelease) ?? []);
  }
  const importer = ['importers', project.importer || '.'];
  const roots = project.importer === '' ? [importer, []] : [importer];
  return roots
    .flatMap((root) => PNPM_SECTIONS.map((section) => [...root, section, library]))
    .map((keys) => yamlValue(lines, [...keys, 'version']) ?? yamlValue(lines, keys))
    .filter((version) => version !== undefined)
    .slice(0, 1)
    .map(plainRelease);
}

function yarnField(entry: readonly string[], name: string): string | undefined {
  return entry
    .find((line) => [`  ${name} `, `  ${name}: `].some((start) => line.startsWith(start)))
    ?.trim()
    .replace(/^\w+:? /u, '')
    .replaceAll(QUOTES, '');
}

function yarnRelease(entry: readonly string[], library: string): string {
  const resolution = yarnField(entry, 'resolution');
  const isReplaced =
    resolution === undefined
      ? yarnField(entry, 'resolved')?.includes(`/${library}/`) === false
      : !new RegExp(`^${escapeRegExp(library)}@(?:npm|patch):`, 'u').test(resolution);
  return isReplaced ? NOT_A_RELEASE : plainRelease(yarnField(entry, 'version'));
}

function yarnLock(text: string, { library, project }: Asked): string[] {
  const lines = text.split(/\r?\n/u);
  return lines.flatMap((line, index) => {
    if (!isContent(line) || line.startsWith(' ')) {
      return [];
    }
    const ranges = yarnSpecifiers(line.trimEnd())
      .filter((specifier) => specifier.startsWith(`${library}@`))
      .map((specifier) => specifier.slice(library.length + 1).replace(/^npm:/u, ''))
      .map((range) => (range.startsWith(`${library}@`) ? range.slice(library.length + 1) : range));
    const isAsked = project === undefined ? ranges.length > 0 : ranges.includes(project.range);
    if (!isAsked) {
      return [];
    }
    const start = index + 1;
    const end = blockEnd(lines, { start, end: lines.length, indent: 0 });
    return [yarnRelease(lines.slice(start, end), library)];
  });
}

function bunRelease(entry: unknown, library: string): string {
  const name = optionalText(listOf(entry)[0]) ?? '';
  return name.startsWith(`${library}@`)
    ? plainRelease(name.slice(library.length + 1))
    : NOT_A_RELEASE;
}

function bunLock(text: string, { library, project }: Asked): string[] {
  const lock: unknown = JSON.parse(text.replaceAll(TRAILING_COMMA, '$<text>$<end>'));
  const packages = fieldsOf(fieldOf(lock, 'packages'));
  if (project === undefined) {
    return Object.entries(packages)
      .map(([key, entry]) => ({ key, release: bunRelease(entry, library) }))
      .filter(({ key, release }) => key === library || release !== NOT_A_RELEASE)
      .map(({ release }) => release);
  }
  const workspace = fieldOf(fieldOf(lock, 'workspaces'), project.importer);
  const own = `${optionalText(fieldOf(workspace, 'name')) ?? ''}/${library}`;
  return workspace === undefined
    ? []
    : [own, library]
        .filter((key) => key in packages)
        .slice(0, 1)
        .map((key) => bunRelease(packages[key], library));
}

export const LOCKFILES = [
  'package-lock.json',
  'npm-shrinkwrap.json',
  'pnpm-lock.yaml',
  'yarn.lock',
  'bun.lock',
] as const;

const READERS: Readonly<Record<(typeof LOCKFILES)[number], Reader>> = {
  'package-lock.json': packageLock,
  'npm-shrinkwrap.json': packageLock,
  'pnpm-lock.yaml': pnpmLock,
  'yarn.lock': yarnLock,
  'bun.lock': bunLock,
};

export function lockedVersions(folder: string, asked: Asked): string[] {
  return LOCKFILES.flatMap((file) =>
    valueOr(() => READERS[file](readFileSync(path.join(folder, file), 'utf8'), asked), []),
  );
}
