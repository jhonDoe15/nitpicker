import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { readCompilerConfigs } from '../compiler.mts';
import { addedDiagnostics, diagnosticCounts } from '../diagnostics.mts';
import { type SurvivorChecker, pathKeys } from './mutate-source.mts';

const ts = typescriptApi();

type PreparedProject = {
  readonly config: TypeScript.ParsedCommandLine;
  readonly baseProgram: TypeScript.Program;
  readonly sourceCache: Map<string, TypeScript.SourceFile>;
  readonly fileMap: ReadonlyMap<string, string>;
  readonly baseline: ReadonlyMap<string, number>;
  readonly baselineErrorCount: number;
};

function isErrorDiagnostic(diagnostic: TypeScript.Diagnostic): boolean {
  return diagnostic.category === ts.DiagnosticCategory.Error;
}

function cachingHost(
  options: TypeScript.CompilerOptions,
  sourceCache: Map<string, TypeScript.SourceFile>,
  override?: { readonly fileName: string; readonly text: string },
): TypeScript.CompilerHost {
  const host = ts.createCompilerHost(options, true);
  const readSource = host.getSourceFile.bind(host);
  Object.assign(host, { useSourceOfProjectReferenceRedirect: () => true });
  host.getSourceFile = (...sourceArguments) => {
    const [fileName, languageVersionOrOptions] = sourceArguments;
    if (override !== undefined && fileName === override.fileName) {
      return ts.createSourceFile(fileName, override.text, languageVersionOrOptions, true);
    }
    const cached = sourceCache.get(fileName);
    if (cached !== undefined) {
      return cached;
    }
    const source = readSource(...sourceArguments);
    if (source !== undefined) {
      sourceCache.set(fileName, source);
    }
    return source;
  };
  return host;
}

function buildProgram(
  config: TypeScript.ParsedCommandLine,
  host: TypeScript.CompilerHost,
  oldProgram?: TypeScript.Program,
): TypeScript.Program {
  return ts.createProgram({
    rootNames: config.fileNames,
    options: config.options,
    ...(config.projectReferences === undefined
      ? {}
      : { projectReferences: config.projectReferences }),
    host,
    ...(oldProgram === undefined ? {} : { oldProgram }),
  });
}

function prepareProject(config: TypeScript.ParsedCommandLine): PreparedProject {
  const sourceCache = new Map<string, TypeScript.SourceFile>();
  const baseProgram = buildProgram(config, cachingHost(config.options, sourceCache));
  const fileMap = new Map<string, string>();
  for (const sourceFile of baseProgram.getSourceFiles()) {
    for (const key of pathKeys(sourceFile.fileName)) {
      fileMap.set(key, sourceFile.fileName);
    }
  }
  const baselineErrors = ts.getPreEmitDiagnostics(baseProgram).filter(isErrorDiagnostic);
  const baseline =
    baselineErrors.length === 0 ? new Map<string, number>() : diagnosticCounts(baselineErrors);
  return {
    config,
    baseProgram,
    sourceCache,
    fileMap,
    baseline,
    baselineErrorCount: baselineErrors.length,
  };
}

function hasAddedErrors(
  diagnostics: readonly TypeScript.Diagnostic[],
  baseline: ReadonlyMap<string, number>,
): boolean {
  const errors = diagnostics.filter(isErrorDiagnostic);
  if (errors.length === 0) {
    return false;
  }
  return baseline.size === 0 || addedDiagnostics(errors, baseline).length > 0;
}

function projectHasCompileError(
  project: PreparedProject,
  programFile: string,
  mutatedText: string,
): boolean {
  const host = cachingHost(project.config.options, project.sourceCache, {
    fileName: programFile,
    text: mutatedText,
  });
  const program = buildProgram(project.config, host, project.baseProgram);
  const local = program
    .getSourceFiles()
    .filter((source) => source.fileName === programFile)
    .flatMap((source) => [
      ...program.getSyntacticDiagnostics(source),
      ...program.getSemanticDiagnostics(source),
    ]);
  return (
    hasAddedErrors(local, project.baseline) ||
    hasAddedErrors(ts.getPreEmitDiagnostics(program), project.baseline)
  );
}

export function openProjectSurvivorChecker(tsconfigPath: string): SurvivorChecker {
  const projects = readCompilerConfigs(tsconfigPath).map(prepareProject);
  return {
    baselineErrorCount: projects.reduce((sum, project) => sum + project.baselineErrorCount, 0),
    hasCompileError(filePath, mutatedText) {
      const keys = pathKeys(filePath);
      for (const project of projects) {
        const programFile = keys
          .map((key) => project.fileMap.get(key))
          .find((found) => found !== undefined);
        if (
          programFile !== undefined &&
          projectHasCompileError(project, programFile, mutatedText)
        ) {
          return Promise.resolve(true);
        }
      }
      return Promise.resolve(false);
    },
    close: () => Promise.resolve(),
  };
}
