import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { ENGINE_SWITCH } from '../engine-extract/engine-dependencies.mts';

type Root = { readonly path: string; readonly prefix: string };

type Request = {
  readonly roots: readonly Root[];
  readonly skip: readonly string[];
  readonly includeOnly?: string;
  readonly extensions: readonly string[];
};

export type SourceOptions = Readonly<Record<string, unknown>>;

export type SourceInputs = {
  readonly fileAndDirectoryArray: unknown;
  readonly options: SourceOptions;
  readonly extensions: readonly string[];
};

type PathKind = { readonly kind: 'directory' | 'file' | 'unreadable' };

const TIME_LIMIT_MS = 10 * 60 * 1000;
const GLOB_CHARACTERS = /[!()*+?@[\\\]{}]/u;

function patternOf(options: SourceOptions, name: string): string | undefined {
  const pattern = fieldOf(options[name], 'path');

  return typeof pattern === 'string' && pattern.length > 0 ? pattern : undefined;
}

function compiles(pattern: string): { readonly valid: boolean; readonly reason?: string } {
  try {
    return { valid: new RegExp(pattern) instanceof RegExp };
  } catch (error) {
    return { valid: false, reason: String(error) };
  }
}

function pathKind(file: string): PathKind {
  try {
    return { kind: statSync(file).isDirectory() ? 'directory' : 'file' };
  } catch {
    return { kind: 'unreadable' };
  }
}

function parsedAnswer(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch (error) {
    return { fallback: `the engine answer is not JSON: ${String(error)}` };
  }
}

function plainInputs(fileAndDirectoryArray: unknown): string[] | undefined {
  const inputs = listOf(fileAndDirectoryArray);
  const plain = inputs.filter(
    (input): input is string => typeof input === 'string' && !GLOB_CHARACTERS.test(input),
  );

  return path.sep === '/' && plain.length === inputs.length ? plain : undefined;
}

type Split = { readonly roots: Root[]; readonly files: string[] };

function splitInputs(inputs: readonly string[], baseDirectory: string): Split | undefined {
  const split: Split = { roots: [], files: [] };

  for (const input of inputs.map((entry) => path.normalize(entry))) {
    const onDisk = path.join(baseDirectory, input);
    const { kind } = pathKind(onDisk);

    if (kind === 'unreadable') {
      return undefined;
    }

    if (kind === 'directory') {
      split.roots.push({ path: path.resolve(onDisk), prefix: path.join(input, '-').slice(0, -1) });
    } else {
      split.files.push(input);
    }
  }

  return split;
}

function checkNotRequired(environment: Environment, reason: string): void {
  if (environment[ENGINE_SWITCH] === 'required') {
    throw new Error(`${ENGINE_SWITCH}=required, but ${reason}`);
  }
}

function walked(request: Request, binary: string): unknown {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-gather-sources-'));

  try {
    const requestFile = path.join(folder, 'request.json');
    const out = path.join(folder, 'out.json');
    writeFileSync(requestFile, JSON.stringify(request));

    const { status, stderr } = runEngineSync(
      ['typescript-gather-sources', '--request', requestFile, '--out', out],
      { binary, timeoutMs: TIME_LIMIT_MS },
    );

    if (status !== 0) {
      throw new Error(
        `typescript-gather-sources ended with status ${String(status)}: ${stderr.trim()}`,
      );
    }

    return parsedAnswer(readFileSync(out, 'utf8'));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

function answerOf(request: Request, binary: string, environment: Environment): unknown {
  try {
    return walked(request, binary);
  } catch (error) {
    checkNotRequired(environment, String(error));

    return { fallback: String(error) };
  }
}

function walkedFiles(request: Request, environment: Environment): string[] | undefined {
  if (request.roots.length === 0) {
    return [];
  }

  const binary = findEngine(environment);

  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');

    return undefined;
  }

  const answer = answerOf(request, binary, environment);
  const files = fieldOf(answer, 'files');

  if (!Array.isArray(files)) {
    checkNotRequired(
      environment,
      `the engine gave up gathering: ${String(fieldOf(answer, 'fallback'))}`,
    );

    return undefined;
  }

  return files.map(String);
}

function requestFor(
  split: Split,
  options: SourceOptions,
  extensions: readonly string[],
): Request | undefined {
  const skip = ['exclude', 'doNotFollow'].flatMap((name) => patternOf(options, name) ?? []);
  const includeOnly = patternOf(options, 'includeOnly');

  if (![...skip, includeOnly ?? ''].every((pattern) => compiles(pattern).valid)) {
    return undefined;
  }

  return {
    roots: split.roots,
    skip,
    ...(includeOnly === undefined ? {} : { includeOnly }),
    extensions,
  };
}

/**
 * The files `gather-initial-sources` starts a cruise from, walked by the engine; undefined when the engine is off,
 * missing or gives up, or for inputs and options it does not walk (globs, missing paths, extra extensions, patterns
 * this Node.js does not compile), so dependency-cruiser gathers them.
 */
export function engineSources(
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

  const split = splitInputs(inputs, baseDirectory);

  if (split === undefined) {
    return undefined;
  }

  const request = requestFor(split, options, extensions);

  if (request === undefined) {
    return undefined;
  }

  const files = walkedFiles(request, environment);

  return files === undefined ? undefined : [...split.files, ...files].sort();
}
