import type { Environment } from '../../../../shared/processes/environment.mts';
import type TypeScript from 'typescript';
import { realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { escapeRegExp, isToolInstalled, resolveTool } from '../typed/tooling.mts';
import { packageHasJavaScriptApi } from '../../typescript-api/api-redirect.mts';
import { chainOf, isTypeScriptApi, parentOf, typescriptApi } from '../typed/typescript-program.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { valueOr } from '../../../../shared/values/attempt/attempt.mts';
import {
  nativeDiagnostics,
  ownNativeDiagnostics,
  settledDiagnostics,
} from './native-diagnostics.mts';
import { settledByOwnCompiler } from './interop/namespace-imports.mts';
import { servedCollected } from './served/served-diagnostics.mts';
import { reportedPreEmitDiagnostics } from './reported/reported-requests.mts';
import {
  changedByTypescript7,
  hasNoInterop,
  withTypescript7Options,
} from './removed-options/typescript7-config.mts';
import { knownToCompiler } from './removed-options/older-compiler.mts';
import {
  type ProgramFiles,
  type ReportsFile,
  configFailure,
  isNonFatalConfigCode,
} from './native-api.mts';
import {
  nativeCompilerPath,
  TSRS_VERSION,
  tsrsPlatformPackage,
  type TypeScriptCompiler,
} from '../typed-engine/compiler-binary.mts';

type ProjectTypeScript = { readonly ts: typeof TypeScript; readonly native?: string };

type Diagnostics = readonly TypeScript.Diagnostic[];

export type PreEmitResult = {
  readonly diagnostics: Diagnostics;
  readonly files?: ProgramFiles | undefined;
};

type NativeResult = PreEmitResult & { readonly callingFiles?: ReadonlySet<string> };

export type PreEmitRequest = {
  readonly ts: typeof TypeScript;
  readonly engine: string;
  readonly configPath: string;
  readonly configName: string | undefined;
  readonly projectRoot: string;
  readonly projectNative: string | undefined;
  readonly scopedConfigPath?: string | undefined;
  readonly compiler?: TypeScriptCompiler;
  readonly environment?: Environment;
  readonly reportsFile?: ReportsFile | undefined;
};

const NO_INPUTS_CODE = 18003;

export function projectTypeScript(projectRoot: string = PACKAGE_ROOT): ProjectTypeScript {
  if (!isToolInstalled('typescript', { projectRoot })) {
    return { ts: typescriptApi() };
  }
  const { root } = resolveTool('typescript', { projectRoot });
  return packageHasJavaScriptApi(root)
    ? {
        ts: requiredTypeScript(
          createRequire(import.meta.url)(path.join(root, 'lib/typescript.js')),
        ),
      }
    : { ts: typescriptApi(), native: root };
}

function requiredTypeScript(api: unknown): typeof TypeScript {
  if (!isTypeScriptApi(api)) {
    throw new TypeError('The project TypeScript API does not load');
  }
  return api;
}

export function loadTypeScript(projectRoot: string = PACKAGE_ROOT): typeof TypeScript {
  return projectTypeScript(projectRoot).ts;
}

export async function preEmitDiagnostics(options: PreEmitRequest): Promise<Diagnostics> {
  return (await preEmitResult(options)).diagnostics;
}

export async function preEmitResult(options: PreEmitRequest): Promise<PreEmitResult> {
  try {
    return await engineDiagnostics(options);
  } catch (error) {
    if (options.configName === undefined || fieldOf(error, 'configError') !== true) {
      throw error;
    }
    const detail = withoutProjectRoot(String(fieldOf(error, 'message')), options.projectRoot);
    throw new Error(`TypeScript config ${options.configName} is invalid: ${detail}`, {
      cause: error,
    });
  }
}

type BundledRequest = PreEmitRequest & {
  readonly compiler: TypeScriptCompiler;
  readonly environment: Environment;
  readonly rewritten: boolean;
  readonly tsserverPath: string | undefined;
};

async function bundledDiagnostics(request: BundledRequest): ReturnType<typeof nativeDiagnostics> {
  const { ts, configPath, projectRoot, projectNative, scopedConfigPath, compiler, environment } =
    request;
  const { reportsFile } = request;
  const served = request.rewritten
    ? undefined
    : await servedCollected({
        configPath,
        scopedConfigPath,
        compiler,
        environment,
        reportedRoot: reportsFile === undefined ? undefined : projectRoot,
      });
  if (served !== undefined) {
    return settledDiagnostics(ts, served, reportsFile);
  }
  return nativeDiagnostics({
    ts,
    configPath,
    projectRoot,
    engineHint: projectNative === undefined,
    scopedConfigPath,
    tsserverPath: request.tsserverPath,
    reportsFile,
  });
}

async function engineDiagnostics(request: PreEmitRequest): Promise<PreEmitResult> {
  const { ts, engine, configPath, projectRoot, projectNative, scopedConfigPath, reportsFile } =
    request;
  if (engine === 'native') {
    const compiler = request.compiler ?? 'tsgo';
    const environment = request.environment ?? {};
    const tsserverPath = compilerServer(compiler, environment);
    const rewritten = projectNative === undefined && changedByTypescript7(configPath);
    const bundledRequest = { ...request, compiler, environment, rewritten, tsserverPath };
    const native = await (projectNative === undefined
      ? withTypescript7Options(configPath, async () => bundledDiagnostics(bundledRequest))
      : bundledDiagnostics(bundledRequest));
    if (native.unsupported !== true) {
      return projectNative === undefined ? withOwnInterop(native, request) : native;
    }
  }
  if (projectNative !== undefined) {
    return ownNativeDiagnostics({
      ts,
      configPath,
      projectRoot,
      apiRoot: projectNative,
      scopedConfigPath,
      reportsFile,
    });
  }
  return { diagnostics: projectDiagnostics(ts, { configPath, projectRoot, reportsFile }) };
}

function withOwnInterop(
  { callingFiles, ...native }: NativeResult,
  { ts, configPath, projectRoot, reportsFile }: PreEmitRequest,
): PreEmitResult {
  if (callingFiles === undefined || !hasNoInterop(configPath)) {
    return native;
  }
  const own = valueOr(
    () => projectDiagnostics(ts, { configPath, projectRoot, reportsFile }),
    undefined,
  );
  return own === undefined
    ? native
    : { ...native, diagnostics: settledByOwnCompiler(native.diagnostics, own, callingFiles) };
}

function compilerServer(
  compiler: TypeScriptCompiler,
  environment: Environment,
): string | undefined {
  if (compiler === 'tsgo') {
    return undefined;
  }
  const server = nativeCompilerPath({ compiler, environment });
  if (server === undefined) {
    throw new Error(
      `"tools.typescript.compiler" is "tsrs", but no tsrs binary for ${tsrsPlatformPackage()} is installed. ` +
        `Install tsrs ${TSRS_VERSION} next to nitpicker, or set TSRS_BINARY to the tsrs executable.`,
    );
  }
  return server;
}

function projectDiagnostics(
  ts: typeof TypeScript,
  {
    configPath,
    projectRoot,
    reportsFile,
  }: Pick<PreEmitRequest, 'configPath' | 'projectRoot' | 'reportsFile'>,
): Diagnostics {
  const configFile = ts.readConfigFile(configPath, (name) => ts.sys.readFile(name));
  if (configFile.error !== undefined) {
    throw configFailure(formatDiagnostic(ts, configFile.error));
  }
  const parsedConfig = ts.parseJsonConfigFileContent(
    configFile.config,
    ts.sys,
    projectRoot,
    undefined,
    configPath,
  );
  const configErrors = knownToCompiler(ts, parsedConfig.errors);
  const fatalErrors = configErrors.filter(
    (error) => !isNonFatalConfigCode(error.code) && error.code !== NO_INPUTS_CODE,
  );
  if (fatalErrors.length > 0) {
    throw configFailure(fatalErrors.map((error) => formatDiagnostic(ts, error)).join('\n'));
  }
  if (parsedConfig.fileNames.length === 0) {
    return ts.sortAndDeduplicateDiagnostics(
      configErrors.filter((error) => error.code !== NO_INPUTS_CODE),
    );
  }
  const program = ts.createProgram({
    rootNames: parsedConfig.fileNames,
    options: parsedConfig.options,
    ...(parsedConfig.projectReferences === undefined
      ? {}
      : { projectReferences: parsedConfig.projectReferences }),
    configFileParsingDiagnostics: configErrors,
  });
  return reportedPreEmitDiagnostics(ts, program, reportsFile);
}

export function formatDiagnostic(ts: typeof TypeScript, diagnostic: TypeScript.Diagnostic): string {
  return ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n').trim();
}

export function withoutProjectRoot(message: string, projectRoot: string): string {
  const roots = [...new Set([projectRoot, realpathSync(projectRoot)])]
    .map((root) => escapeRegExp(root.replaceAll('\\', '/')))
    .sort((left, right) => right.length - left.length);
  const pattern = new RegExp(`(?<![\\w.\\-/])(?:${roots.join('|')})(?:/|(?![\\w-]|\\.\\w))`, 'gu');
  return message.replaceAll(pattern, (match) => (match.endsWith('/') ? '' : '.'));
}

function deepestNodeAt(
  ts: typeof TypeScript,
  sourceFile: TypeScript.SourceFile,
  position: number,
): TypeScript.Node {
  const pending: TypeScript.Node[] = [sourceFile];
  for (const candidate of pending) {
    ts.forEachChild(candidate, (child) => {
      if (child.pos <= position && position < child.end) {
        pending.push(child);
      }
    });
  }
  return pending.at(-1) ?? sourceFile;
}

function declaredName(ts: typeof TypeScript, current: TypeScript.Node): string | undefined {
  const named =
    ts.isFunctionDeclaration(current) ||
    ts.isClassDeclaration(current) ||
    ts.isMethodDeclaration(current) ||
    ts.isPropertyDeclaration(current) ||
    ts.isVariableDeclaration(current);
  return named ? current.name?.getText() : undefined;
}

export function enclosingSymbol(
  ts: typeof TypeScript,
  sourceFile: TypeScript.SourceFile,
  position: number,
): string | undefined {
  const names = chainOf(deepestNodeAt(ts, sourceFile, position), parentOf)
    .map((current) => declaredName(ts, current))
    .filter((name) => name !== undefined);
  return names.length === 0 ? undefined : names.reverse().join('.');
}
