import { isPlainObject } from '../../../../../shared/values/readers.mts';
import { memo } from '../../../../../shared/rules/decided/typed/memo.mts';
import { runPythonEngine } from '../../../catalog/engine/python-engine-run.mts';
import { processEnvironment } from '../../execution/process-environment.config.mts';
import { isImportsByFile } from '../typed/coupling-types.mts';
import type { ImportsByFile } from '../typed/python-graph-types.mts';

export type EngineReport = {
  readonly functions: readonly unknown[];
  readonly classes: Readonly<Record<string, unknown>>;
  readonly imports: ImportsByFile;
  readonly findings: readonly unknown[];
};

export type EngineContext = {
  readonly projectRoot: string;
  readonly env?: Readonly<Record<string, string | undefined>>;
};

type Scanned = { readonly files: ReadonlySet<string>; readonly imports: ImportsByFile };

const scans = memo<EngineContext, Scanned>();
const NOTHING: EngineReport = {
  functions: [],
  classes: {},
  imports: {},
  findings: [],
};

function reportOf(value: unknown): EngineReport {
  if (isPlainObject(value) && value['schemaVersion'] === 1 && value['command'] === 'python') {
    const { functions, classes, imports, findings } = value;
    if (
      Array.isArray(functions) &&
      isPlainObject(classes) &&
      isImportsByFile(imports) &&
      Array.isArray(findings)
    ) {
      return { functions, classes, imports, findings };
    }
  }
  throw new TypeError('The Python engine report is malformed');
}

export function pythonEngine(context: EngineContext, files: readonly string[]): EngineReport {
  if (files.length === 0) {
    return NOTHING;
  }
  const environment = { ...processEnvironment(), ...context.env };
  return reportOf(runPythonEngine(context.projectRoot, files, environment));
}

export function measure(context: EngineContext, files: readonly string[]): EngineReport {
  const report = pythonEngine(context, files);
  scans.remember(context, { files: new Set(files), imports: report.imports });
  return report;
}

export function scanFiles(
  context: EngineContext,
  files: readonly string[],
  root = context.projectRoot,
): ImportsByFile {
  const known = root === context.projectRoot ? scans.get(context) : undefined;
  const missing = files.filter((file) => known?.files.has(file) !== true);
  const extra = pythonEngine({ ...context, projectRoot: root }, missing);
  const imports: ImportsByFile = { ...known?.imports, ...extra.imports };
  return Object.fromEntries(
    files.flatMap((file) => {
      const found = imports[file];
      return found === undefined ? [] : [[file, found]];
    }),
  );
}
