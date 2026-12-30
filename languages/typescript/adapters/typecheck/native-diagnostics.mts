import type TypeScript from 'typescript';
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingError,
} from '../../../../shared/messages/troubleshooting.mts';
import { resolveTool } from '../../../../core/tooling/tool-resolution.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import {
  type Collected,
  type NativeApi,
  type NativeDiagnostic,
  type NativeOutcome,
  type NativeProgram,
  type NativeRequest,
  type ProgramFiles,
  type ReportsFile,
  apiConstructorOf,
  configFailure,
  isNonFatalConfigCode,
  openedProjects,
  withoutConfigLocation,
  withoutRootConfigLocation,
} from './native-api.mts';
import { appendAll } from '../../../../shared/lists/lists.mts';
import { namesNamespaceImport } from './interop/namespace-imports.mts';
import { reportedOf } from './reported/reported-files.mts';
import { asksGlobalDiagnostics } from './globals/global-diagnostics.mts';
import { checkedRequests, reportedFileNames } from './reported/reported-requests.mts';

type Started =
  | { readonly api: NativeApi; readonly startError?: undefined }
  | { readonly api?: undefined; readonly startError: unknown };

type SourceFileOf = (fileName: string) => TypeScript.SourceFile;

const NO_INPUTS_CODE = 18003;
const REMOVED_OPTION_CODES = new Set([5102, 5108]);
const ENGINE_HINT =
  'Set "tools": { "typescript": { "engine": "project" } } in nitpicker.config.json ' +
  "to type check with the project's own TypeScript instead.";

export function apiEntry(
  versions: Readonly<Record<string, string | undefined>> = process.versions,
): string {
  return versions['deno'] === undefined && versions['bun'] === undefined
    ? 'typescript/sync'
    : 'typescript/async';
}

type Checked = {
  readonly diagnostics: readonly TypeScript.Diagnostic[];
  readonly files?: ProgramFiles | undefined;
};

export async function nativeDiagnostics({
  ts,
  configPath,
  projectRoot,
  engineHint,
  entry = apiEntry(),
  scopedConfigPath,
  tsserverPath,
  reportsFile,
}: Omit<NativeRequest, 'apiRoot'>): Promise<NativeOutcome> {
  const { api, startError } = await startedApi({ projectRoot, entry, tsserverPath });
  if (api === undefined) {
    return { unsupported: true, cause: startError };
  }
  const hint = engineHint ? `\n${ENGINE_HINT}` : '';
  const collected = await collectedBy(api, { configPath, scopedConfigPath, hint, reportsFile });
  return settledDiagnostics(ts, collected, reportsFile);
}

export async function ownNativeDiagnostics({
  ts,
  configPath,
  projectRoot,
  apiRoot,
  entry = apiEntry(),
  scopedConfigPath,
  reportsFile,
}: Omit<NativeRequest, 'engineHint'> & { readonly apiRoot: string }): Promise<Checked> {
  const { api, startError } = await startedApi({ projectRoot, apiRoot, entry });
  if (api === undefined) {
    throw ownStartError(startError);
  }
  const collected = await collectedBy(api, { configPath, scopedConfigPath, hint: '', reportsFile });
  return ownDiagnostics(ts, collected, reportsFile);
}

async function collectedBy(
  api: NativeApi,
  { hint, ...request }: Omit<CollectedRequest, 'api'> & { hint: string },
): Promise<Collected> {
  try {
    return await collectedDiagnostics({ api, ...request });
  } catch (error) {
    throw troubleshootingError(
      `TypeScript 7 type check failed: ${String(fieldOf(error, 'message'))}${hint}`,
      hint === '' ? undefined : TROUBLESHOOTING_ANCHORS.engineUnavailable,
      { cause: error },
    );
  } finally {
    await api.close();
  }
}

function ownStartError(cause: unknown): Error {
  return new Error(
    `The project's TypeScript 7 compiler did not start: ${String(fieldOf(cause, 'message'))}. ` +
      'Install the typescript package with its platform binary.',
    { cause },
  );
}

export async function startedApi({
  projectRoot,
  apiRoot = resolveTool('@typescript/native').root,
  entry,
  tsserverPath,
}: Pick<NativeRequest, 'projectRoot' | 'apiRoot' | 'tsserverPath'> & {
  readonly entry: string;
}): Promise<Started> {
  const apiPath = resolvedEntry(apiRoot, entry);
  let api: NativeApi | undefined;
  try {
    const API = apiConstructorOf(await import(pathToFileURL(apiPath).href));
    api = new API({ cwd: projectRoot, ...(tsserverPath === undefined ? {} : { tsserverPath }) });
    await api.ensureInitialized();
    return { api };
  } catch (error) {
    await api?.close();
    return { startError: error };
  }
}

function resolvedEntry(apiRoot: string, entry: string): string {
  const resolve = createRequire(path.join(apiRoot, 'package.json')).resolve;
  try {
    return resolve(entry);
  } catch (error) {
    const older = entry.replace(/^typescript\//u, 'typescript/unstable/');
    if (older === entry) {
      throw error;
    }
    return resolve(older);
  }
}

async function programFiles(
  api: NativeApi,
  program: NativeProgram,
  scopedConfigPath: string,
): Promise<ProgramFiles | undefined> {
  const complete = await program.getSourceFileNames();
  const scoped = (await openedProjects(api, [scopedConfigPath])).find(
    ({ configFileName }) => path.resolve(configFileName) === path.resolve(scopedConfigPath),
  );
  return scoped === undefined
    ? undefined
    : { complete, scoped: await scoped.program.getSourceFileNames() };
}

type CollectedRequest = {
  readonly api: NativeApi;
  readonly configPath: string;
  readonly scopedConfigPath: string | undefined;
  readonly reportsFile: ReportsFile | undefined;
};

async function collectedDiagnostics({
  api,
  configPath,
  scopedConfigPath,
  reportsFile,
}: CollectedRequest): Promise<Collected> {
  const [project] = await openedProjects(api, [configPath]);
  if (project === undefined) {
    throw new Error(`TypeScript 7 opened no project for ${configPath}`);
  }
  const { program, compilerOptions } = project;
  const emitsDeclarations =
    compilerOptions['declaration'] === true || compilerOptions['composite'] === true;
  const reported = await reportedFileNames(program, reportsFile);
  const asksGlobals = await asksGlobalDiagnostics(compilerOptions, { files: reported, program });
  const requests = checkedRequests(program, { files: reported, emitsDeclarations, asksGlobals });
  const configErrors = (await program.getConfigFileParsingDiagnostics()).map((diagnostic) =>
    withoutRootConfigLocation(diagnostic, configPath),
  );
  const diagnostics = (await program.getProgramDiagnostics()).map(withoutConfigLocation);
  for (const request of requests) {
    appendAll(diagnostics, await request());
  }
  const files =
    scopedConfigPath === undefined || configErrors.length + diagnostics.length === 0
      ? undefined
      : await programFiles(api, program, scopedConfigPath);
  return { hasRootFiles: project.rootFiles.length > 0, configErrors, diagnostics, files };
}

export function settledDiagnostics(
  ts: typeof TypeScript,
  { hasRootFiles, configErrors, diagnostics, files }: Collected,
  reportsFile?: ReportsFile,
): NativeOutcome {
  if (!hasRootFiles && configErrors.every(({ code }) => code === NO_INPUTS_CODE)) {
    return { diagnostics: [], files, callsNamespace: false };
  }
  if (configErrors.length > 0 || diagnostics.some(({ code }) => REMOVED_OPTION_CODES.has(code))) {
    return { unsupported: true };
  }
  const reported = reportedOf(diagnostics, reportsFile);
  const callsNamespace = reported.some(namesNamespaceImport);
  return { ...shapedDiagnostics(ts, reported), files, callsNamespace };
}

function ownDiagnostics(
  ts: typeof TypeScript,
  { hasRootFiles, configErrors, diagnostics, files }: Collected,
  reportsFile: ReportsFile | undefined,
): Checked {
  const fatalErrors = configErrors.filter(
    ({ code }) => code !== NO_INPUTS_CODE && !isNonFatalConfigCode(code),
  );
  if (fatalErrors.length > 0) {
    throw configFailure(fatalErrors.map(({ text }) => text).join('\n'));
  }
  const reported = configErrors.filter(({ code }) => code !== NO_INPUTS_CODE);
  const shaped = hasRootFiles ? reportedOf(diagnostics, reportsFile) : [];
  return { ...shapedDiagnostics(ts, shaped, reported), files };
}

function shapedDiagnostics(
  ts: typeof TypeScript,
  diagnostics: readonly NativeDiagnostic[],
  configErrors: readonly NativeDiagnostic[] = [],
): { readonly diagnostics: readonly TypeScript.Diagnostic[] } {
  const sourceFileOf = sourceFileReader(ts, { withPath: true });
  const configFileOf = sourceFileReader(ts, { withPath: false });
  return {
    diagnostics: ts.sortAndDeduplicateDiagnostics([
      ...configErrors.map((diagnostic) => typeScriptShaped(diagnostic, configFileOf)),
      ...diagnostics.map((diagnostic) => typeScriptShaped(diagnostic, sourceFileOf)),
    ]),
  };
}

function sourceFileReader(
  ts: typeof TypeScript,
  { withPath }: { readonly withPath: boolean },
): SourceFileOf {
  const sourceFiles = new Map<string, TypeScript.SourceFile>();
  return (fileName) => {
    const known = sourceFiles.get(fileName);
    if (known !== undefined) {
      return known;
    }
    const text = ts.sys.readFile(fileName);
    if (text === undefined) {
      throw new Error(`TypeScript 7 reported a diagnostic in ${fileName}, which cannot be read`);
    }
    const sourceFile = ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true);
    if (withPath) {
      Object.assign(sourceFile, {
        path: ts.sys.useCaseSensitiveFileNames ? fileName : fileName.toLowerCase(),
      });
    }
    sourceFiles.set(fileName, sourceFile);
    return sourceFile;
  };
}

export function typeScriptShaped(
  diagnostic: NativeDiagnostic,
  sourceFileOf: SourceFileOf,
): TypeScript.Diagnostic {
  const located = diagnostic.fileName !== undefined && diagnostic.pos >= 0;
  return {
    file: diagnostic.fileName === undefined ? undefined : sourceFileOf(diagnostic.fileName),
    start: located ? diagnostic.pos : undefined,
    length: located ? diagnostic.end - diagnostic.pos : undefined,
    code: diagnostic.code,
    category: diagnostic.category,
    messageText:
      (diagnostic.messageChain ?? []).length === 0 ? diagnostic.text : messageChain(diagnostic),
  };
}

function messageChain(diagnostic: NativeDiagnostic): TypeScript.DiagnosticMessageChain {
  return {
    messageText: diagnostic.text,
    category: diagnostic.category,
    code: diagnostic.code,
    next: (diagnostic.messageChain ?? []).map(messageChain),
  };
}
