import type TypeScript from 'typescript';
import path from 'node:path';
import { fieldOf } from '../../../../shared/values/readers.mts';

type Awaitable<T> = T | Promise<T>;

const NON_FATAL_CONFIG_CODES = new Set([5023, 5025]);

export type ReportsFile = (fileName: string) => boolean;

export type NativeDiagnostic = {
  readonly fileName?: string | undefined;
  readonly pos: number;
  readonly end: number;
  readonly code: number;
  readonly category: TypeScript.DiagnosticCategory;
  readonly text: string;
  readonly messageChain?: readonly NativeDiagnostic[];
  readonly relatedInformation?: readonly NativeDiagnostic[];
};

export type DiagnosticRequest = () => Awaitable<readonly NativeDiagnostic[]>;

type FileDiagnosticRequest = (files?: readonly string[]) => Awaitable<readonly NativeDiagnostic[]>;

export type NativeProgram = {
  readonly getSyntacticDiagnostics: FileDiagnosticRequest;
  readonly getGlobalDiagnostics: DiagnosticRequest;
  readonly getBindDiagnostics: FileDiagnosticRequest;
  readonly getSemanticDiagnostics: FileDiagnosticRequest;
  readonly getDeclarationDiagnostics: FileDiagnosticRequest;
  readonly getConfigFileParsingDiagnostics: DiagnosticRequest;
  readonly getProgramDiagnostics: DiagnosticRequest;
  readonly getSourceFileNames: () => Awaitable<readonly string[]>;
};

export type NativeProject = {
  readonly configFileName: string;
  readonly program: NativeProgram;
  readonly compilerOptions: Readonly<Record<string, unknown>>;
  readonly rootFiles: readonly string[];
};

type ParsedProject = {
  readonly configFileName: string;
  readonly program: NativeProgram;
  readonly parsedCommandLine: {
    readonly options: Readonly<Record<string, unknown>>;
    readonly fileNames: readonly string[];
  };
};

type OpenRequest = { readonly openProjects: readonly string[] };

type NativeSnapshotUpdate = {
  readonly fileSystem?: {
    readonly kind: 'layer';
    readonly files: Readonly<Record<string, string>>;
  };
  readonly ensurePrograms?: boolean;
};

export type NativeSnapshot = {
  getProjects(): readonly ParsedProject[];
  update?(request: NativeSnapshotUpdate): Awaitable<NativeSnapshot>;
  dispose?(): Awaitable<void>;
};

export type NativeApi = {
  ensureInitialized(): Awaitable<void>;
  close(): Awaitable<void>;
  createSnapshot?(request: OpenRequest): Awaitable<NativeSnapshot>;
  updateSnapshot?(request: OpenRequest): Awaitable<{ getProjects(): readonly NativeProject[] }>;
};

export function snapshotProjects(snapshot: NativeSnapshot): readonly NativeProject[] {
  return snapshot.getProjects().map(({ configFileName, program, parsedCommandLine }) => ({
    configFileName,
    program,
    compilerOptions: parsedCommandLine.options,
    rootFiles: parsedCommandLine.fileNames,
  }));
}

export async function openedProjects(
  api: NativeApi,
  configPaths: readonly string[],
): Promise<readonly NativeProject[]> {
  const request = { openProjects: configPaths };
  if (api.createSnapshot !== undefined) {
    return snapshotProjects(await api.createSnapshot(request));
  }
  if (api.updateSnapshot === undefined) {
    throw new TypeError('The TypeScript 7 API has no way to open a project');
  }
  return (await api.updateSnapshot(request)).getProjects();
}

type ApiOptions = { readonly cwd: string; readonly tsserverPath?: string };

type NativeApiConstructor = new (options: ApiOptions) => NativeApi;

export type ProgramFiles = {
  readonly complete: readonly string[];
  readonly scoped: readonly string[];
};

export type Collected = {
  readonly hasRootFiles: boolean;
  readonly configErrors: readonly NativeDiagnostic[];
  readonly diagnostics: readonly NativeDiagnostic[];
  readonly files?: ProgramFiles | undefined;
};

export type NativeOutcome =
  | {
      readonly diagnostics: readonly TypeScript.Diagnostic[];
      readonly files?: ProgramFiles | undefined;
      readonly callsNamespace: boolean;
      readonly unsupported?: undefined;
    }
  | {
      readonly unsupported: true;
      readonly cause?: unknown;
      readonly diagnostics?: undefined;
      readonly files?: undefined;
    };

export type NativeRequest = {
  readonly ts: typeof TypeScript;
  readonly configPath: string;
  readonly projectRoot: string;
  readonly apiRoot?: string | undefined;
  readonly engineHint: boolean;
  readonly entry?: string;
  readonly scopedConfigPath?: string | undefined;
  readonly tsserverPath?: string | undefined;
  readonly reportsFile?: ReportsFile | undefined;
};

function isApiConstructor(value: unknown): value is NativeApiConstructor {
  return typeof value === 'function';
}

export function apiConstructorOf(module: unknown): NativeApiConstructor {
  const api = fieldOf(module, 'API');
  if (!isApiConstructor(api)) {
    throw new TypeError('The TypeScript 7 API module has no API class');
  }
  return api;
}

export function isNonFatalConfigCode(code: number): boolean {
  return NON_FATAL_CONFIG_CODES.has(code);
}

export function configFailure(message: string): Error & { readonly configError: true } {
  return Object.assign(new Error(message), { configError: true as const });
}

export function withoutRootConfigLocation(
  diagnostic: NativeDiagnostic,
  configPath: string,
): NativeDiagnostic {
  return diagnostic.fileName !== undefined &&
    path.resolve(diagnostic.fileName) === path.resolve(configPath)
    ? { ...diagnostic, fileName: undefined, pos: -1, end: -1 }
    : diagnostic;
}

export function withoutConfigLocation(diagnostic: NativeDiagnostic): NativeDiagnostic {
  return diagnostic.fileName?.endsWith('.json') === true
    ? { ...diagnostic, fileName: undefined, pos: -1, end: -1 }
    : diagnostic;
}
