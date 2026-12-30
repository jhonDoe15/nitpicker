import path from 'node:path';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { failureReason } from '../cruiser-hooks/extract-dependencies.mts';
import type { SkippedFile } from '../cruiser/cruiser-process.mts';
import { type CliSettings, type Options, fields } from '../cruiser/cli-steps.mts';
import { type Cruiser, call } from '../cruiser/cruiser-source.mts';

type Reader = {
  readonly dependencies: (file: string) => unknown;
  readonly resolution: (file: string, dependency: unknown) => unknown;
};

export type CruiserAnswers = {
  readonly answer: (questions: readonly unknown[]) => Promise<readonly unknown[]>;
  /** The files dependency-cruiser could not read, whose imports the graph leaves out. */
  readonly skipped: ReadonlyMap<string, SkippedFile>;
};

async function readerOf(
  settings: CliSettings,
  options: Options,
  cruiser: Cruiser,
): Promise<Reader> {
  const { resolveOptions, transpileOptions } = settings;
  const [normalize, extract, resolve, isFollowable] = await Promise.all([
    cruiser.exported('main/resolve-options/normalize.mjs'),
    cruiser.exported('extract/extract-dependencies.mjs'),
    cruiser.exported('extract/resolve/index.mjs'),
    cruiser.exported('extract/resolve/module-classifiers.mjs', 'isFollowable'),
  ]);
  const { tsConfig } = transpileOptions;
  const resolving = await call(normalize, [resolveOptions, options, tsConfig]);
  const base = textOf(options['baseDir']);
  call(isFollowable, ['', { ...fields(resolving), bustTheCache: true }]);
  return {
    dependencies: (file) => call(extract, [file, options, resolving, transpileOptions]),
    resolution: (file, dependency) => {
      const folder = path.join(base, path.dirname(file));
      return call(resolve, [dependency, base, folder, resolving, transpileOptions]);
    },
  };
}

function resolutionOf(reader: Reader, file: string, dependency: unknown): unknown {
  try {
    return reader.resolution(file, dependency);
  } catch {
    return {};
  }
}

/** Answers what the engine asks about single files and names with dependency-cruiser, loaded at the first question. */
export function cruiserAnswers(
  settings: CliSettings,
  options: Options,
  cruiser: Cruiser,
): CruiserAnswers {
  const skipped = new Map<string, SkippedFile>();
  let reader: Promise<Reader> | undefined;
  function dependenciesOf(read: Reader, file: string): unknown {
    try {
      return { dependencies: read.dependencies(file) };
    } catch (error) {
      skipped.set(file, { file, reason: failureReason(error) });
      return { dependencies: [] };
    }
  }
  return {
    skipped,
    async answer(questions) {
      reader ??= readerOf(settings, options, cruiser);
      const read = await reader;
      return questions.map((question) => {
        const file = textOf(fieldOf(question, 'file'));
        const dependency = fieldOf(question, 'dependency');
        return dependency === undefined
          ? dependenciesOf(read, file)
          : resolutionOf(read, file, dependency);
      });
    },
  };
}
