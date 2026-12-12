import { existsSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import type TypeScript from 'typescript';
import path from 'node:path';
import {
  prepareSnapshotDependencies,
  removeSnapshotDependencies,
} from '../typed/static-checks.mts';
import {
  type Layout,
  layoutTransformFor,
  readHeadPolicy,
  readLayout,
  typecheckEngine,
} from '../typed/head-policy.mts';
import { policyTestRunner } from '../../preset/test-runner/policy-runner.mts';
import {
  isUntypedRunnerGlobal,
  missingRunnerTypes,
} from '../../preset/test-runner/vocabulary/runner-types.mts';
import type { StaticCheckOptions, TypecheckOptions } from './arguments.mts';
import { type Finding, isProjectFile, projectFile, hash, policyFile } from './shared.mts';
import {
  type LinkedPolicyFile,
  linkPolicyFile,
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../typed/tooling.mts';
import { diagnosticMessages } from '../typecheck/compiler-hints.mts';
import {
  enclosingSymbol,
  preEmitResult,
  projectTypeScript,
} from '../typecheck/typescript-program.mts';
import { withAssetImportHint } from '../typecheck/asset-import-hint.mts';
import { withoutDependentDiagnostics } from '../typecheck/dependent-diagnostics.mts';
import { configuredCompiler } from '../typed-engine/compiler-binary.mts';
import {
  type ProgramFileLists,
  contextOnlyFiles,
  contextOnlyOf,
  contextRoots,
} from '../typecheck/context-only/context-only-files.mts';

export { contextOnlyFiles } from '../typecheck/context-only/context-only-files.mts';

const SCOPED_CONFIG = '.nitpicker-diff-typecheck-scoped.json';

type TypeScriptDiagnostics = {
  readonly diagnostics: readonly TypeScript.Diagnostic[];
  readonly projectRoot: string;
  readonly analyzerName: string;
  readonly configRelativePath: string;
  readonly ts: typeof TypeScript;
};

type DiagnosticFilter = {
  readonly layout: Pick<ReturnType<typeof readLayout>, 'isExcluded' | 'isTestFile'>;
  readonly contextOnly: ReadonlySet<string>;
  readonly projectRoot: string;
  readonly runner: string;
  readonly untyped: boolean;
};

function diagnosticFilter(
  contextOnly: ReadonlySet<string>,
  projectRoot: string,
  layout: DiagnosticFilter['layout'],
): DiagnosticFilter {
  const runner = policyTestRunner(readHeadPolicy(), projectRoot);
  const untyped = missingRunnerTypes(runner, projectRoot) !== undefined;
  return { layout, contextOnly, projectRoot, runner, untyped };
}

function scopedConfig(
  targetPath: string,
  roots: readonly string[] | undefined,
): { readonly path: string; readonly remove: () => void } | undefined {
  if (roots === undefined) {
    return undefined;
  }
  const scopedPath = path.join(path.dirname(targetPath), SCOPED_CONFIG);
  writeFileSync(
    scopedPath,
    JSON.stringify({ extends: `./${path.basename(targetPath)}`, files: roots }),
    { flag: 'wx' },
  );
  trackTemporaryPath(scopedPath);
  return {
    path: scopedPath,
    remove: () => {
      untrackTemporaryPath(scopedPath);
      rmSync(scopedPath, { force: true });
    },
  };
}

export function isReportedDiagnostic(
  diagnostic: TypeScript.Diagnostic,
  filter: DiagnosticFilter,
): boolean {
  if (diagnostic.file === undefined) {
    return true;
  }
  if (!isProjectFile(filter.projectRoot, diagnostic.file.fileName)) {
    return false;
  }
  const file = projectFile(filter.projectRoot, diagnostic.file.fileName);
  const untypedGlobal =
    filter.untyped &&
    filter.layout.isTestFile(file) &&
    isUntypedRunnerGlobal(diagnostic, filter.runner);
  return !(filter.layout.isExcluded(file) || filter.contextOnly.has(file) || untypedGlobal);
}

type TypecheckRun = {
  readonly options: TypecheckOptions;
  readonly ts: typeof TypeScript;
  readonly native: string | undefined;
  readonly targetPath: string;
  readonly configRelativePath: string | undefined;
};

type ContextOnlyRequest = {
  readonly roots: readonly string[] | undefined;
  readonly files: ProgramFileLists | undefined;
  readonly targetPath: string;
  readonly projectRoot: string;
  readonly layout: Layout;
  readonly ts: typeof TypeScript;
};

function contextOnlyFor(request: ContextOnlyRequest): ReadonlySet<string> {
  const { roots, files, targetPath, projectRoot, layout, ts } = request;
  if (roots === undefined) {
    return new Set();
  }
  return files === undefined
    ? contextOnlyFiles(targetPath, projectRoot, { layout, ts })
    : contextOnlyOf(projectRoot, files);
}

async function reportedDiagnostics(run: TypecheckRun): Promise<TypeScript.Diagnostic[]> {
  const { options, ts, native, targetPath, configRelativePath } = run;
  const { projectRoot, environment } = options;
  const layout = readLayout();
  const roots = contextRoots(targetPath, projectRoot, layout);
  const scoped = scopedConfig(targetPath, roots);
  try {
    const { diagnostics, files } = await preEmitResult({
      ts,
      engine: typecheckEngine(),
      compiler: configuredCompiler(environment),
      environment,
      configPath: targetPath,
      configName: configRelativePath,
      projectRoot,
      projectNative: native,
      scopedConfigPath: scoped?.path,
    });
    const contextOnly = contextOnlyFor({ roots, files, targetPath, projectRoot, layout, ts });
    const filter = diagnosticFilter(contextOnly, projectRoot, layout);
    return withoutDependentDiagnostics(diagnostics)
      .map((diagnostic) => withProjectConfigFile(diagnostic, targetPath, options))
      .filter((diagnostic) => isReportedDiagnostic(diagnostic, filter));
  } finally {
    scoped?.remove();
  }
}

export async function runTypecheck(options: TypecheckOptions): Promise<Finding[]> {
  const { ts, native } = projectTypeScript(options.liveProjectRoot);
  const preparedDependencies = prepareSnapshotDependencies(options);
  let installedConfig: LinkedPolicyFile | undefined;
  try {
    installedConfig = installTypeScriptConfig(options);
    const { targetPath } = installedConfig;
    const configRelativePath =
      extendedProjectConfig(targetPath, options.projectRoot) ?? options.configRelativePath;
    const diagnostics = await reportedDiagnostics({
      options,
      ts,
      native,
      targetPath,
      configRelativePath,
    });
    return normalizeTypeScriptDiagnostics({
      ts,
      diagnostics,
      projectRoot: options.projectRoot,
      analyzerName: options.analyzerName,
      configRelativePath,
    });
  } finally {
    try {
      installedConfig?.remove();
    } finally {
      removeSnapshotDependencies(preparedDependencies);
    }
  }
}

export function normalizeTypeScriptDiagnostics({
  diagnostics,
  projectRoot,
  analyzerName,
  configRelativePath,
  ts,
}: TypeScriptDiagnostics): Finding[] {
  const occurrences = new Map<string, number>();
  return diagnostics.map((diagnostic) => {
    const { message, display } = diagnosticMessages(ts, diagnostic, projectRoot);
    const relativePath =
      diagnostic.file === undefined
        ? configRelativePath
        : projectFile(projectRoot, diagnostic.file.fileName);
    const symbol: string | undefined =
      diagnostic.file === undefined || diagnostic.start === undefined
        ? undefined
        : enclosingSymbol(ts, diagnostic.file, diagnostic.start);
    const semanticKey = JSON.stringify([diagnostic.code, relativePath, symbol ?? '', message]);
    const occurrence = (occurrences.get(semanticKey) ?? 0) + 1;
    occurrences.set(semanticKey, occurrence);
    const finding: Finding = {
      tool: analyzerName,
      rule: `TS${String(diagnostic.code)}`,
      path: relativePath,
      identity: [
        `diagnostic:${String(diagnostic.code)}`,
        `message:${hash(message)}`,
        `symbol:${symbol ?? ''}`,
        `occurrence:${String(occurrence)}`,
      ].join('|'),
      message: withAssetImportHint(diagnostic.code, display),
      classification: 'enforceable',
    };
    if (symbol !== undefined) {
      finding.symbol = symbol;
    }
    if (diagnostic.file !== undefined && diagnostic.start !== undefined) {
      const location = diagnostic.file.getLineAndCharacterOfPosition(diagnostic.start);
      finding.location = {
        line: location.line + 1,
        column: location.character + 1,
      };
    }
    return finding;
  });
}

function installTypeScriptConfig(options: StaticCheckOptions): LinkedPolicyFile {
  return linkPolicyFile(
    policyFile(options, options.configRelativePath),
    path.join(options.projectRoot, '.nitpicker-diff-typecheck.json'),
    layoutTransformFor(options.configRelativePath, readLayout(), { projectRootFiles: true }),
  );
}

function extendedProjectConfig(configPath: string, projectRoot: string): string | undefined {
  const config: unknown = JSON.parse(readFileSync(configPath, 'utf8'));
  const extended =
    typeof config === 'object' && config !== null && 'extends' in config
      ? config.extends
      : undefined;
  if (typeof extended !== 'string') {
    return undefined;
  }
  const configDirectory = path.dirname(configPath);
  const extendedPath = path.resolve(configDirectory, extended);
  if (!extendedPath.startsWith(configDirectory + path.sep)) {
    return undefined;
  }
  return existsSync(extendedPath) ? projectFile(projectRoot, extendedPath) : undefined;
}

function insideProject(projectRoot: string, filePath: string): boolean {
  const relative = path.relative(realpathSync(projectRoot), realpathSync(filePath));
  return (
    relative.length > 0 &&
    relative !== '..' &&
    !relative.startsWith(`..${path.sep}`) &&
    !path.isAbsolute(relative)
  );
}

function withProjectConfigFile(
  diagnostic: TypeScript.Diagnostic,
  configPath: string,
  { projectRoot }: { readonly projectRoot: string },
): TypeScript.Diagnostic {
  const fileName = diagnostic.file?.fileName;
  if (
    fileName === undefined ||
    !fileName.endsWith('.json') ||
    (path.resolve(fileName) !== configPath && insideProject(projectRoot, fileName))
  ) {
    return diagnostic;
  }
  return { ...diagnostic, file: undefined, start: undefined, length: undefined };
}
