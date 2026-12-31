import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { isPlainObject, parseJson } from '../../../../../shared/values/readers.mts';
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

const scans = new WeakMap<EngineContext, Scanned>();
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
  const binary = findEngine({ ...processEnvironment(), ...context.env });
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-python-'));
  try {
    const listing = path.join(folder, 'files.txt');
    const output = path.join(folder, 'report.json');
    writeFileSync(listing, files.join('\n'));
    const result = runEngineSync(
      ['python', '--root', context.projectRoot, '--files', listing, '--out', output],
      { binary },
    );
    if (result.status !== 0) {
      throw new Error(`The Python engine failed: ${result.stderr}`);
    }
    return reportOf(parseJson(readFileSync(output, 'utf8')));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export function measure(context: EngineContext, files: readonly string[]): EngineReport {
  const report = pythonEngine(context, files);
  scans.set(context, { files: new Set(files), imports: report.imports });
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
