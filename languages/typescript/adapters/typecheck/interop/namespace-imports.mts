import type TypeScript from 'typescript';
import path from 'node:path';
import { appendAll } from '../../../../../shared/lists/lists.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { parsedByOlderApi } from '../../../typescript-api/older-config/older-config.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import type { NativeDiagnostic, ReportsFile } from '../native-api.mts';
import { reportedPreEmitDiagnostics } from '../reported/reported-requests.mts';

const ORIGINATES_AT_NAMESPACE_IMPORT = 7038;

type Diagnostics = readonly TypeScript.Diagnostic[];

type CheckedConfig = {
  readonly configPath: string;
  readonly reportsFile?: ReportsFile | undefined;
};

type InteropErrors = { readonly added: ReadonlySet<string>; readonly hidden: Diagnostics };

export function namesNamespaceImport(diagnostic: NativeDiagnostic): boolean {
  const pending = [diagnostic];
  for (const { relatedInformation = [], messageChain = [] } of pending) {
    appendAll(pending, relatedInformation);
    appendAll(pending, messageChain);
  }
  return pending.some(({ code }) => code === ORIGINATES_AT_NAMESPACE_IMPORT);
}

function placeOf({ code, file, start }: TypeScript.Diagnostic): string {
  return `${String(code)}:${String(start)}:${String(file?.fileName)}`;
}

function interopErrors({ configPath, reportsFile }: CheckedConfig): InteropErrors {
  const ts = typescriptApi();
  const read: { readonly config?: unknown } = ts.readConfigFile(configPath, (file) =>
    ts.sys.readFile(file),
  );
  const parsed = parsedByOlderApi(ts, read.config, {
    directory: path.dirname(configPath),
    configPath,
  });
  function programWith(esModuleInterop: boolean): TypeScript.Program {
    return ts.createProgram({
      rootNames: parsed.fileNames,
      options: { ...parsed.options, allowSyntheticDefaultImports: true, esModuleInterop },
    });
  }
  function located(program: TypeScript.Program): Diagnostics {
    return reportedPreEmitDiagnostics(ts, program, reportsFile).filter(
      ({ file }) => file !== undefined,
    );
  }
  const withInterop = located(programWith(true));
  const without = located(programWith(false));
  const placesWith = new Set(withInterop.map(placeOf));
  const placesWithout = new Set(without.map(placeOf));
  return {
    added: new Set([...placesWith].filter((place) => !placesWithout.has(place))),
    hidden: without.filter((diagnostic) => !placesWith.has(placeOf(diagnostic))),
  };
}

export function withoutInteropErrors(native: Diagnostics, config: CheckedConfig): Diagnostics {
  const errors = valueOr(() => interopErrors(config), undefined);
  return errors === undefined
    ? native
    : [...native.filter((diagnostic) => !errors.added.has(placeOf(diagnostic))), ...errors.hidden];
}
