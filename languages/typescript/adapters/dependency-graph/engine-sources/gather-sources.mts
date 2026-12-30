import { type Dirent, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';
import { extensionOf } from '../engine-modules/dependency-types.mts';

export type SourceOptions = Readonly<Record<string, unknown>>;

export type SourceInputs = {
  readonly fileAndDirectoryArray: unknown;
  readonly options: SourceOptions;
  readonly extensions: readonly string[];
};

type Filters = {
  readonly skip: readonly RegExp[];
  readonly includeOnly: RegExp | undefined;
  readonly extensions: ReadonlySet<string>;
};

const UNDECODED_NAME = '\uFFFD';
const GLOB_CHARACTERS = /[!()*+?@[\\\]{}]/u;

function patternsOf(options: SourceOptions, name: string): RegExp[] {
  const pattern = fieldOf(options[name], 'path');

  return typeof pattern === 'string' && pattern.length > 0 ? [new RegExp(pattern)] : [];
}

function plainInputs(fileAndDirectoryArray: unknown): string[] | undefined {
  const inputs = listOf(fileAndDirectoryArray);
  const plain = inputs.filter(
    (input): input is string => typeof input === 'string' && !GLOB_CHARACTERS.test(input),
  );

  return path.sep === '/' && plain.length === inputs.length ? plain : undefined;
}

function isFolder(file: string, entry: Dirent): boolean | undefined {
  return entry.isSymbolicLink() || entry.name.includes(UNDECODED_NAME)
    ? statSync(file, { throwIfNoEntry: false })?.isDirectory()
    : entry.isDirectory();
}

function sourcesUnder(folder: string, prefix: string, filters: Filters): string[] {
  return readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const label = `${prefix}${entry.name}`;

    if (filters.skip.some((pattern) => pattern.test(label))) {
      return [];
    }

    const file = path.join(folder, entry.name);
    const nested = isFolder(file, entry);

    if (nested === true) {
      return sourcesUnder(file, `${label}/`, filters);
    }

    const kept =
      nested === false &&
      filters.extensions.has(extensionOf(label)) &&
      filters.includeOnly?.test(label) !== false;

    return kept ? [label] : [];
  });
}

function sourcesOf(input: string, baseDirectory: string, filters: Filters): string[] {
  const folder = path.join(baseDirectory, input);

  return statSync(folder).isDirectory()
    ? sourcesUnder(folder, path.join(input, '-').slice(0, -1), filters)
    : [input];
}

/**
 * The files `gather-initial-sources` starts a cruise from. It asks the disk about every entry, where a listing
 * already tells files from folders. Undefined with the switch off and for inputs that are not plain paths or need
 * extra extensions, so dependency-cruiser gathers them.
 */
export function plainSources(
  { fileAndDirectoryArray, options, extensions }: SourceInputs,
  environment: Environment,
): string[] | undefined {
  const inputs = plainInputs(fileAndDirectoryArray);
  const baseDirectory = options['baseDir'];

  if (
    environment[ENGINE_SWITCH] === 'off' ||
    inputs === undefined ||
    typeof baseDirectory !== 'string' ||
    listOf(options['extraExtensionsToScan']).length > 0
  ) {
    return undefined;
  }

  const filters = {
    skip: ['exclude', 'doNotFollow'].flatMap((name) => patternsOf(options, name)),
    includeOnly: patternsOf(options, 'includeOnly')[0],
    extensions: new Set(extensions),
  };

  return inputs.flatMap((input) => sourcesOf(path.normalize(input), baseDirectory, filters)).sort();
}
