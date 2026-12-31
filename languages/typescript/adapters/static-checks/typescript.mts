import { existsSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import type TypeScript from 'typescript';
import path from 'node:path';
import { prepareSnapshotDependencies, removeSnapshotDependencies } from './dependencies.mts';
import { hash } from '../../../../shared/rules/finding-parts.mts';
import { type Layout, layoutTransformFor } from '../typed/head-policy.mts';
import type { TypecheckOptions } from './arguments.mts';
import { type Finding, projectFile, policyFile } from './shared.mts';
import {
  type DiagnosticFilter,
  isReportedDiagnostic,
} from '../typecheck/reported/diagnostic-filter.mts';
import { policyTestRunner } from '../../preset/test-runner/policy-runner.mts';
import {
  isUntypedRunnerGlobal,
  missingRunnerTypes,
} from '../../preset/test-runner/vocabulary/runner-types.mts';
import type { LinkedPolicyFile } from '../typed/tooling.mts';
import { readHeadPolicy, readLayout, typecheckEngine } from '../../preset/head-policy.mts';
import { linkPolicyFile } from '../../../../core/tooling/policy-links.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { diagnosticMessages } from '../typecheck/compiler-hints.mts';
import {
  enclosingSymbol,
  preEmitResult,
  projectTypeScript,
} from '../typecheck/typescript-program.mts';
import { withAssetImportHint } from '../typecheck/asset-import-hint.mts';
import { withoutDependentDiagnostics } from '../typecheck/dependent-diagnostics.mts';
import { projectFiles } from '../typecheck/reported/reported-files.mts';
import { configuredCompiler } from '../typed-engine/compiler-binary.mts';
import {
  type ProgramFileLists,
  contextOnlyFiles,
  contextOnlyOf,
  contextRoots,
} from '../typecheck/context-only/context-only-files.mts';

import { parseJsonc } from '../../../../shared/jsonc/jsonc.mts';

export { contextOnlyFiles } from '../typecheck/context-only/context-only-files.mts';
export { isReportedDiagnostic } from '../typecheck/reported/diagnostic-filter.mts';

function diagnosticFilter(
  contextOnly: ReadonlySet<string>,
  projectRoot: string,
  layout: DiagnosticFilter['layout'],
): DiagnosticFilter {
  const runner = policyTestRunner(readHeadPolicy(), projectRoot);
  const untyped = missingRunnerTypes(runner, projectRoot) !== undefined;
  return {
    layout,
    contextOnly,
    projectRoot,
    isUntypedGlobal: (diagnostic) => untyped && isUntypedRunnerGlobal(diagnostic, runner),
  };
}

const SCOPED_CONFIG = '.nitpicker-diff-typecheck-scoped.json';

type TypeScriptDiagnostics = {
  readonly diagnostics: readonly TypeScript.Diagnostic[];
  readonly projectRoot: string;
  readonly liveProjectRoot?: string | undefined;
  readonly analyzerName: string;
  readonly configRelativePath: string;
  readonly ts: typeof TypeScript;
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
};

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
  const { projectRoot, environment, beside } = options;
  const layout = readLayout();
  const roots = contextRoots(targetPath, projectRoot, layout);
  const scoped = scopedConfig(targetPath, roots);
  try {
    const { diagnostics, files } = await preEmitResult({
      ts,
      engine: typecheckEngine(),
      compiler: configuredCompiler(environment),
      environment,
      beside,
      configPath: targetPath,
      configName: configRelativePath,
      projectRoot,
      projectNative: native,
      scopedConfigPath: scoped?.path,
      reportsFile: projectFiles(projectRoot),
    });
    if (diagnostics.length === 0) {
      return [];
    }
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
      liveProjectRoot: options.liveProjectRoot,
      analyzerName: options.analyzerName,
      configRelativePath,
      environment: options.environment,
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
  liveProjectRoot = projectRoot,
  analyzerName,
  configRelativePath,
  ts,
  environment,
}: TypeScriptDiagnostics): Finding[] {
  const roots = { projectRoot, liveProjectRoot, environment };
  const occurrences = new Map<string, number>();
  return diagnostics.map((diagnostic) => {
    const { identified, display } = diagnosticMessages(ts, diagnostic, roots);
    const relativePath =
      diagnostic.file === undefined
        ? configRelativePath
        : projectFile(projectRoot, diagnostic.file.fileName);
    const symbol: string | undefined =
      diagnostic.file === undefined || diagnostic.start === undefined
        ? undefined
        : enclosingSymbol(ts, diagnostic.file, diagnostic.start);
    const semanticKey = JSON.stringify([diagnostic.code, relativePath, symbol ?? '', identified]);
    const occurrence = (occurrences.get(semanticKey) ?? 0) + 1;
    occurrences.set(semanticKey, occurrence);
    const finding: Finding = {
      tool: analyzerName,
      rule: `TS${String(diagnostic.code)}`,
      path: relativePath,
      identity: [
        `diagnostic:${String(diagnostic.code)}`,
        `message:${hash(identified)}`,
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

function installTypeScriptConfig(options: TypecheckOptions): LinkedPolicyFile {
  return linkPolicyFile(
    policyFile(options, options.configRelativePath),
    path.join(options.projectRoot, '.nitpicker-diff-typecheck.json'),
    layoutTransformFor(options.configRelativePath, readLayout(), {
      projectRootFiles: true,
      environment: options.environment,
    }),
  );
}

function extendedProjectConfig(configPath: string, projectRoot: string): string | undefined {
  const config = parseJsonc(readFileSync(configPath, 'utf8'));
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
