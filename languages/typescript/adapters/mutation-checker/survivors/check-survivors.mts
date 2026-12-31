import { readFile } from 'node:fs/promises';
import { pathInside } from '../../../../../shared/filesystem.mts';
import { typecheckEngine } from '../../../preset/head-policy.mts';
import type { QualityAreaOptions } from '../../quality-areas/typed/area-types.mts';
import type { Mutant, MutationFile, MutationReport } from '../../quality-areas/typed/mutation.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import {
  acceptOlderOptions,
  checksWithNewerTypeScript,
} from '../../typecheck/removed-options/older-checker.mts';
import {
  type SurvivorChecker,
  hasSurvivingMutants,
  isSurvivorStatus,
  mutatedSourceText,
} from './mutate-source.mts';
import { openNativeSurvivorChecker } from './native-session.mts';
import { openProjectSurvivorChecker } from './project-session.mts';

const ts = typescriptApi();

export type MutationTsconfig = {
  readonly tsconfigPath: string;
  readonly writeRelaxed: () => Promise<void>;
};

export type OpenedMutationChecker = {
  readonly checker: SurvivorChecker;
  readonly tsconfigPath: string;
  readonly baselineErrors: boolean;
  readonly native: boolean;
};

async function openForEngine(
  options: QualityAreaOptions,
  tsconfigPath: string,
  engine: string,
): Promise<{ readonly checker: SurvivorChecker; readonly native: boolean }> {
  if (engine === 'native') {
    const nativeChecker = await openNativeSurvivorChecker({
      projectRoot: options.projectRoot,
      tsconfigPath,
    });
    if (nativeChecker !== undefined) {
      return { checker: nativeChecker, native: true };
    }
  }
  if (checksWithNewerTypeScript(options.projectRoot)) {
    await acceptOlderOptions(tsconfigPath);
  }
  return { checker: openProjectSurvivorChecker(tsconfigPath), native: false };
}

export async function openMutationChecker({
  options,
  tsconfig,
  engine = typecheckEngine(),
}: {
  readonly options: QualityAreaOptions;
  readonly tsconfig: MutationTsconfig;
  readonly engine?: string;
}): Promise<OpenedMutationChecker> {
  const strict = await openForEngine(options, tsconfig.tsconfigPath, engine);
  if (strict.checker.baselineErrorCount === 0) {
    return { ...strict, tsconfigPath: tsconfig.tsconfigPath, baselineErrors: false };
  }
  await strict.checker.close();
  await tsconfig.writeRelaxed();
  const relaxed = await openForEngine(options, tsconfig.tsconfigPath, engine);
  return {
    ...relaxed,
    tsconfigPath: tsconfig.tsconfigPath,
    baselineErrors: relaxed.checker.baselineErrorCount > 0,
  };
}

type CheckedFile = {
  readonly absolutePath: string;
  readonly source: ReturnType<typeof ts.createSourceFile>;
  readonly checker: SurvivorChecker;
};

async function checkedMutant(
  { absolutePath, source, checker }: CheckedFile,
  mutant: Mutant,
): Promise<Mutant> {
  if (!isSurvivorStatus(mutant.status)) {
    return mutant;
  }
  const mutated = mutatedSourceText(source, mutant);
  const compileError =
    mutated !== undefined && (await checker.hasCompileError(absolutePath, mutated));
  return compileError ? { ...mutant, status: 'CompileError' } : mutant;
}

async function checkFileMutants(
  [filePath, file]: readonly [string, MutationFile],
  { projectRoot, checker }: { readonly projectRoot: string; readonly checker: SurvivorChecker },
): Promise<MutationFile> {
  const mutants = file.mutants ?? [];
  if (!mutants.some((mutant) => isSurvivorStatus(mutant.status))) {
    return file;
  }
  const absolutePath = pathInside(projectRoot, filePath);
  if (absolutePath === undefined) {
    return file;
  }
  const text = await readFile(absolutePath, 'utf8');
  const source = ts.createSourceFile(absolutePath, text, ts.ScriptTarget.Latest, true);
  const checked: Mutant[] = [];
  for (const mutant of mutants) {
    checked.push(await checkedMutant({ absolutePath, source, checker }, mutant));
  }
  return { ...file, mutants: checked };
}

export async function checkSurvivingMutants(
  report: MutationReport,
  {
    options,
    tsconfig,
    engine = typecheckEngine(),
  }: {
    readonly options: QualityAreaOptions;
    readonly tsconfig: MutationTsconfig;
    readonly engine?: string;
  },
): Promise<MutationReport> {
  if (report.files === undefined || !hasSurvivingMutants(report)) {
    return report;
  }
  const { checker } = await openMutationChecker({ options, tsconfig, engine });
  try {
    const entries: [string, MutationFile][] = [];
    for (const [filePath, file] of Object.entries(report.files)) {
      const checking = { projectRoot: options.projectRoot, checker };
      entries.push([filePath, await checkFileMutants([filePath, file], checking)]);
    }
    return { ...report, files: Object.fromEntries(entries) };
  } finally {
    await checker.close();
  }
}
