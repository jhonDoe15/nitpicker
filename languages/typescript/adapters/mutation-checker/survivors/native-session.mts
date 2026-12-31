import type TypeScript from 'typescript';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import {
  type NativeApi,
  type NativeDiagnostic,
  type NativeProject,
  type NativeSnapshot,
  snapshotProjects,
} from '../../typecheck/native-api.mts';
import { apiEntry, startedApi, typeScriptShaped } from '../../typecheck/native-diagnostics.mts';
import { addedDiagnostics, diagnosticCounts } from '../diagnostics.mts';
import { type SurvivorChecker, pathKeys } from './mutate-source.mts';
import {
  type OpenedConfig,
  type ProjectIndex,
  collectBaseline,
  createSourceReader,
  emitsDeclarations,
  indexProjects,
  isNativeError,
  openConfigPaths,
} from './native-projects.mts';

const ts = typescriptApi();

type MutatedCheck = {
  readonly programFile: string;
  readonly mutatedText: string;
  readonly projectFiles: ReadonlyMap<string, ReadonlySet<string>>;
  readonly baseline: ReadonlyMap<string, number>;
  readonly sourceCache: Map<string, TypeScript.SourceFile>;
};

function hasAddedErrors(
  diagnostics: readonly NativeDiagnostic[],
  baseline: ReadonlyMap<string, number>,
  {
    sourceCache,
    override,
  }: {
    readonly sourceCache: Map<string, TypeScript.SourceFile>;
    readonly override: { readonly fileName: string; readonly source: TypeScript.SourceFile };
  },
): boolean {
  const errors = diagnostics.filter(isNativeError);
  if (errors.length === 0) {
    return false;
  }
  if (baseline.size === 0) {
    return true;
  }
  const reader = createSourceReader(sourceCache, override);
  return (
    addedDiagnostics(
      errors.map((diagnostic) => typeScriptShaped(diagnostic, reader)),
      baseline,
    ).length > 0
  );
}

async function localFileDiagnostics(
  project: NativeProject,
  programFile: string,
): Promise<readonly NativeDiagnostic[]> {
  const diagnostics: NativeDiagnostic[] = [];
  appendAll(diagnostics, await project.program.getSyntacticDiagnostics([programFile]));
  appendAll(diagnostics, await project.program.getBindDiagnostics([programFile]));
  appendAll(diagnostics, await project.program.getSemanticDiagnostics([programFile]));
  return diagnostics;
}

async function allProjectDiagnostics(
  projects: readonly NativeProject[],
): Promise<readonly NativeDiagnostic[]> {
  const diagnostics: NativeDiagnostic[] = [];
  for (const project of projects) {
    appendAll(diagnostics, await project.program.getBindDiagnostics());
    appendAll(diagnostics, await project.program.getSemanticDiagnostics());
    appendAll(diagnostics, await project.program.getGlobalDiagnostics());
    if (emitsDeclarations(project)) {
      appendAll(diagnostics, await project.program.getDeclarationDiagnostics());
    }
  }
  return diagnostics;
}

async function checkMutatedSnapshot(
  snapshot: NativeSnapshot,
  { programFile, mutatedText, projectFiles, baseline, sourceCache }: MutatedCheck,
): Promise<boolean> {
  const projects = snapshotProjects(snapshot);
  const override = {
    fileName: programFile,
    source: ts.createSourceFile(programFile, mutatedText, ts.ScriptTarget.Latest, true),
  };
  for (const project of projects) {
    if (projectFiles.get(project.configFileName)?.has(programFile) !== true) {
      continue;
    }
    const local = await localFileDiagnostics(project, programFile);
    if (hasAddedErrors(local, baseline, { sourceCache, override })) {
      return true;
    }
  }
  return hasAddedErrors(await allProjectDiagnostics(projects), baseline, { sourceCache, override });
}

async function disposeAll(
  api: NativeApi,
  snapshot: NativeSnapshot | undefined,
  cleanup: () => Promise<void>,
): Promise<void> {
  try {
    await snapshot?.dispose?.();
  } finally {
    try {
      await api.close();
    } finally {
      await cleanup();
    }
  }
}

function baselineCounts(
  baselineErrors: readonly NativeDiagnostic[],
  sourceCache: Map<string, TypeScript.SourceFile>,
): ReadonlyMap<string, number> {
  if (baselineErrors.length === 0) {
    return new Map<string, number>();
  }
  const reader = createSourceReader(sourceCache);
  return diagnosticCounts(baselineErrors.map((diagnostic) => typeScriptShaped(diagnostic, reader)));
}

function buildChecker({
  api,
  snapshot,
  updateSnapshot,
  opened,
  baselineErrors,
  index,
}: {
  readonly api: NativeApi;
  readonly snapshot: NativeSnapshot;
  readonly updateSnapshot: NonNullable<NativeSnapshot['update']>;
  readonly opened: OpenedConfig;
  readonly baselineErrors: readonly NativeDiagnostic[];
  readonly index: ProjectIndex;
}): SurvivorChecker {
  const sourceCache = new Map<string, TypeScript.SourceFile>();
  const baseline = baselineCounts(baselineErrors, sourceCache);
  return {
    baselineErrorCount: baselineErrors.length,
    async hasCompileError(filePath, mutatedText) {
      const programFile = pathKeys(filePath)
        .map((key) => index.fileMap.get(key))
        .find((found) => found !== undefined);
      if (programFile === undefined) {
        return false;
      }
      const mutated = await updateSnapshot({
        fileSystem: { kind: 'layer', files: { [programFile]: mutatedText } },
        ensurePrograms: true,
      });
      try {
        return await checkMutatedSnapshot(mutated, {
          programFile,
          mutatedText,
          projectFiles: index.projectFiles,
          baseline,
          sourceCache,
        });
      } finally {
        await mutated.dispose?.();
      }
    },
    close: () => disposeAll(api, snapshot, opened.cleanup),
  };
}

async function openNativeSnapshot(
  api: NativeApi,
  createSnapshot: NonNullable<NativeApi['createSnapshot']>,
  opened: OpenedConfig,
): Promise<SurvivorChecker | undefined> {
  let snapshot: NativeSnapshot | undefined;
  try {
    snapshot = await createSnapshot({ openProjects: opened.configPaths });
    if (snapshot.update === undefined) {
      await disposeAll(api, snapshot, opened.cleanup);
      return undefined;
    }
    const projects = snapshotProjects(snapshot);
    const baselineErrors = await collectBaseline(projects);
    if (baselineErrors === undefined) {
      await disposeAll(api, snapshot, opened.cleanup);
      return undefined;
    }
    const index = await indexProjects(projects);
    return buildChecker({
      api,
      snapshot,
      updateSnapshot: snapshot.update.bind(snapshot),
      opened,
      baselineErrors,
      index,
    });
  } catch (error) {
    await disposeAll(api, snapshot, opened.cleanup);
    throw error;
  }
}

export async function openNativeSurvivorChecker({
  projectRoot,
  tsconfigPath,
  entry = apiEntry(),
  start = startedApi,
}: {
  readonly projectRoot: string;
  readonly tsconfigPath: string;
  readonly entry?: string;
  readonly start?: typeof startedApi;
}): Promise<SurvivorChecker | undefined> {
  const { api } = await start({ projectRoot, entry });
  if (api?.createSnapshot === undefined) {
    await api?.close();
    return undefined;
  }
  const createSnapshot = api.createSnapshot.bind(api);
  let opened: OpenedConfig;
  try {
    opened = await openConfigPaths(tsconfigPath);
  } catch (error) {
    await api.close();
    throw error;
  }
  return openNativeSnapshot(api, createSnapshot, opened);
}
