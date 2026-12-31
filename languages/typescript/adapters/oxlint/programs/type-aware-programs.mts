import { lstatSync } from 'node:fs';
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { fieldsOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import type { LintResult } from '../plan/oxlint-shapes.mts';
import type { TypedLinter } from './typed-linter/typed-linter-choice.mts';
import {
  globalDeclarationFiles,
  listProgramFiles,
  resolvesImports,
} from './global-declarations.mts';

export const FILES_PER_PROGRAM_VARIABLE = 'NITPICKER_TYPE_AWARE_FILES_PER_PROGRAM';

const FILES_PER_PROGRAM: Readonly<Record<TypedLinter['name'], number>> = {
  tsgolint: 500,
  tsrs: 10_000,
};
const STAGE_CONFIG = 'tsconfig.json';

type ProgramRun = {
  readonly stage: string;
  readonly files: readonly string[];
  readonly compiler: string | undefined;
  readonly linter: TypedLinter['name'];
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
};

type Lint = (files: readonly string[]) => Promise<LintResult[]>;

export function programSlices(files: readonly string[], perProgram: number): string[][] {
  const sorted = [...files].sort();
  const count = Math.max(1, Math.ceil(sorted.length / perProgram));
  const size = Math.ceil(sorted.length / count);
  return Array.from({ length: count }, (_slice, index) =>
    sorted.slice(index * size, (index + 1) * size),
  ).filter((slice) => slice.length > 0);
}

function filesPerProgram({ environment, linter }: ProgramRun): number {
  const configured = Number(environment[FILES_PER_PROGRAM_VARIABLE]);
  return Number.isInteger(configured) && configured > 0 ? configured : FILES_PER_PROGRAM[linter];
}

function splits(configPath: string, fileCount: number, perProgram: number): boolean {
  return fileCount > perProgram && isWrittenConfig(configPath) && resolvesImports(configPath);
}

export async function lintInPrograms(run: ProgramRun, lint: Lint): Promise<LintResult[]> {
  const configPath = path.join(run.stage, STAGE_CONFIG);
  const perProgram = filesPerProgram(run);
  const listing = splits(configPath, run.files.length, perProgram)
    ? await listProgramFiles(run)
    : undefined;
  const listed = new Set(listing?.files ?? []);
  const inProgram = run.files.filter((file) => listed.has(path.join(run.stage, file)));
  if (listing === undefined || inProgram.length <= perProgram) {
    return lint(run.files);
  }
  const outside = run.files.filter((file) => !listed.has(path.join(run.stage, file)));
  const results: LintResult[] = outside.length === 0 ? [] : await lint(outside);
  const slices = programSlices(inProgram, perProgram);
  return appendAll(
    results,
    await lintSlices({ stage: run.stage, slices, shared: globalDeclarationFiles(listing) }, lint),
  );
}

async function lintSlices(
  {
    stage,
    slices,
    shared,
  }: {
    readonly stage: string;
    readonly slices: readonly (readonly string[])[];
    readonly shared: readonly string[];
  },
  lint: Lint,
): Promise<LintResult[]> {
  const configPath = path.join(stage, STAGE_CONFIG);
  const original = await readFile(configPath, 'utf8');
  const results: LintResult[] = [];
  try {
    for (const slice of slices) {
      const roots = [...shared, ...slice.map((file) => path.join(stage, file))];
      await writeFile(configPath, slicedConfig(original, roots));
      appendAll(results, await lint(slice));
    }
  } finally {
    await writeFile(configPath, original);
  }
  return results;
}

function isWrittenConfig(configPath: string): boolean {
  return lstatSync(configPath, { throwIfNoEntry: false })?.isFile() === true;
}

function slicedConfig(original: string, roots: readonly string[]): string {
  const config = fieldsOf(parseJson(original));
  return JSON.stringify({
    ...config,
    include: [],
    files: [...new Set([...listOf(config['files']), ...roots])],
  });
}
