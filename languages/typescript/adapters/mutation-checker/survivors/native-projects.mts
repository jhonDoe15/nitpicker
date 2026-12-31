import { rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type TypeScript from 'typescript';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { fieldOf, listOf, optionalText } from '../../../../../shared/values/readers.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import {
  type NativeDiagnostic,
  type NativeProject,
  withoutConfigLocation,
  withoutRootConfigLocation,
} from '../../typecheck/native-api.mts';
import {
  typescript7Overrides,
  withTypescript7CompilerOptions,
} from '../../typecheck/removed-options/typescript7-config.mts';
import { pathKeys } from './mutate-source.mts';

const ts = typescriptApi();

const PROBE_CONFIG = '.nitpicker-diff-tsconfig.stryker-probe.json';
const PROBE_OPTIONS = { noCheck: false, noEmit: true };
const NO_INPUT_CODES = new Set([18002, 18003]);
const REMOVED_OPTION_CODES = new Set([5102, 5108]);
const OVERWRITE_INPUT_CODE = 5055;

export type OpenedConfig = {
  readonly configPaths: readonly string[];
  readonly cleanup: () => Promise<void>;
};

export type ProjectIndex = {
  readonly fileMap: ReadonlyMap<string, string>;
  readonly projectFiles: ReadonlyMap<string, ReadonlySet<string>>;
};

function hasProjectReferences(tsconfigPath: string): boolean {
  const read = ts.readConfigFile(tsconfigPath, (name) => ts.sys.readFile(name));
  return listOf(fieldOf(read.config, 'references')).length > 0;
}

function referencedPathsOf(file: string): string[] {
  const read = ts.readConfigFile(file, (name) => ts.sys.readFile(name));
  return listOf(fieldOf(read.config, 'references')).flatMap((reference) => {
    const refPath = optionalText(fieldOf(reference, 'path'));
    if (refPath === undefined) {
      return [];
    }
    const resolved = path.resolve(path.dirname(file), refPath);
    return [resolved.endsWith('.json') ? resolved : path.join(resolved, 'tsconfig.json')];
  });
}

function collectConfigPaths(rootConfigPath: string): readonly string[] {
  const pending = [path.resolve(rootConfigPath)];
  const visited = new Set<string>();
  for (const file of pending) {
    if (visited.has(file)) {
      continue;
    }
    visited.add(file);
    appendAll(pending, referencedPathsOf(file));
  }
  return [...visited];
}

function probeCompilerOptions(tsconfigPath: string): Record<string, unknown> {
  const overrides = typescript7Overrides(tsconfigPath);
  return overrides === undefined
    ? PROBE_OPTIONS
    : { ...withTypescript7CompilerOptions({}, overrides), ...PROBE_OPTIONS };
}

export async function openConfigPaths(tsconfigPath: string): Promise<OpenedConfig> {
  if (hasProjectReferences(tsconfigPath)) {
    return { configPaths: collectConfigPaths(tsconfigPath), cleanup: () => Promise.resolve() };
  }
  const probePath = trackTemporaryPath(path.join(path.dirname(tsconfigPath), PROBE_CONFIG));
  const probe = {
    extends: `./${path.basename(tsconfigPath)}`,
    compilerOptions: probeCompilerOptions(tsconfigPath),
  };
  await writeFile(probePath, `${JSON.stringify(probe)}\n`);
  return {
    configPaths: [probePath],
    cleanup: async () => {
      await rm(probePath, { force: true });
      untrackTemporaryPath(probePath);
    },
  };
}

export function isNativeError(diagnostic: NativeDiagnostic): boolean {
  return diagnostic.category === ts.DiagnosticCategory.Error;
}

export function emitsDeclarations(project: NativeProject): boolean {
  return (
    project.compilerOptions['declaration'] === true || project.compilerOptions['composite'] === true
  );
}

async function projectBaselineDiagnostics(
  project: NativeProject,
): Promise<{ readonly unsupported: boolean; readonly errors: readonly NativeDiagnostic[] }> {
  const { program, configFileName, rootFiles } = project;
  const configErrors = (await program.getConfigFileParsingDiagnostics()).map((diagnostic) =>
    withoutRootConfigLocation(diagnostic, configFileName),
  );
  if (rootFiles.length === 0 && configErrors.every(({ code }) => NO_INPUT_CODES.has(code))) {
    return { unsupported: false, errors: [] };
  }
  if (configErrors.length > 0) {
    return { unsupported: true, errors: [] };
  }
  const diagnostics: NativeDiagnostic[] = (await program.getProgramDiagnostics()).map(
    withoutConfigLocation,
  );
  appendAll(diagnostics, await program.getSyntacticDiagnostics());
  appendAll(diagnostics, await program.getBindDiagnostics());
  appendAll(diagnostics, await program.getSemanticDiagnostics());
  appendAll(diagnostics, await program.getGlobalDiagnostics());
  if (emitsDeclarations(project)) {
    appendAll(diagnostics, await program.getDeclarationDiagnostics());
  }
  const unsupported = diagnostics.some(
    ({ code }) => REMOVED_OPTION_CODES.has(code) || code === OVERWRITE_INPUT_CODE,
  );
  return { unsupported, errors: unsupported ? [] : diagnostics.filter(isNativeError) };
}

export async function collectBaseline(
  projects: readonly NativeProject[],
): Promise<readonly NativeDiagnostic[] | undefined> {
  const baselineErrors: NativeDiagnostic[] = [];
  for (const project of projects) {
    const checked = await projectBaselineDiagnostics(project);
    if (checked.unsupported) {
      return undefined;
    }
    appendAll(baselineErrors, checked.errors);
  }
  return baselineErrors;
}

function mapFile(fileMap: Map<string, string>, fileName: string): void {
  for (const key of pathKeys(fileName)) {
    fileMap.set(key, fileName);
  }
}

export async function indexProjects(projects: readonly NativeProject[]): Promise<ProjectIndex> {
  const fileMap = new Map<string, string>();
  const projectFiles = new Map<string, Set<string>>();
  for (const project of projects) {
    const names = new Set<string>();
    for (const fileName of await project.program.getSourceFileNames()) {
      names.add(fileName);
      mapFile(fileMap, fileName);
    }
    projectFiles.set(project.configFileName, names);
  }
  return { fileMap, projectFiles };
}

export function createSourceReader(
  cache: Map<string, TypeScript.SourceFile>,
  override?: { readonly fileName: string; readonly source: TypeScript.SourceFile },
): (fileName: string) => TypeScript.SourceFile {
  return (fileName) => {
    if (override !== undefined && fileName === override.fileName) {
      return override.source;
    }
    const cached = cache.get(fileName);
    if (cached !== undefined) {
      return cached;
    }
    const text = ts.sys.readFile(fileName) ?? '';
    const source = ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true);
    cache.set(fileName, source);
    return source;
  };
}
