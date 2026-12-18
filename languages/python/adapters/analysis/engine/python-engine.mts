import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import { isPlainObject, parseJson } from '../../../../../shared/values/readers.mts';
import { detectTargetVersion } from '../../../catalog/python-project.mts';
import { isImportsByFile } from '../typed/coupling-types.mts';
import type { ImportsByFile } from '../typed/python-graph-types.mts';

type Report = {
  canonical: Record<string, unknown>;
  functions: unknown[];
  classes: Record<string, unknown>;
  imports: ImportsByFile;
  findings: unknown[];
};

type Context = { projectRoot: string; env?: Readonly<Record<string, string | undefined>> };
type Scan = Pick<Report, 'imports' | 'canonical'> & { files: Set<string> };
const scans = new WeakMap<Context, Scan>();

function reportOf(value: unknown): Report {
  if (isPlainObject(value) && value['schemaVersion'] === 1 && value['command'] === 'python') {
    const { functions, classes, imports, findings, canonical } = value;
    if (
      isPlainObject(canonical) &&
      Array.isArray(functions) &&
      isPlainObject(classes) &&
      isImportsByFile(imports) &&
      Array.isArray(findings)
    ) {
      return { functions, classes, imports, findings, canonical };
    }
  }
  throw new TypeError('Invalid Python engine report');
}

export function pythonEngine(
  context: Context,
  files: readonly string[],
  target = detectTargetVersion(context.projectRoot),
): Report {
  if (files.length === 0) {
    return { canonical: {}, functions: [], classes: {}, imports: {}, findings: [] };
  }
  const binary = findEngine({ ...process.env, ...context.env });
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-python-'));
  try {
    const listing = path.join(folder, 'files.txt');
    const output = path.join(folder, 'report.json');
    writeFileSync(listing, files.join('\n'));
    const result = runEngineSync(
      [
        'python',
        '--root',
        context.projectRoot,
        '--files',
        listing,
        '--target-version',
        target,
        '--out',
        output,
      ],
      { binary },
    );
    if (result.status !== 0) {
      throw new Error(result.stderr || 'The Python engine failed');
    }
    return reportOf(parseJson(readFileSync(output, 'utf8')));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export function measure(context: Context, files: string[]): Report {
  const report = pythonEngine(context, files);
  scans.set(context, {
    files: new Set(files),
    imports: report.imports,
    canonical: report.canonical,
  });
  return report;
}

export function canAnalyze(context: Context, file: string): boolean {
  const scan = scans.get(context);
  return !scan?.files.has(file) || Object.hasOwn(scan.imports, file);
}

export function scanFiles(
  context: Context,
  files: readonly string[],
  root = context.projectRoot,
): Pick<Report, 'imports' | 'canonical'> {
  const scan = root === context.projectRoot ? scans.get(context) : undefined;
  const missing = files.filter((file) => !scan?.files.has(file));
  const extra = pythonEngine({ ...context, projectRoot: root }, missing);
  const imports = { ...scan?.imports, ...extra.imports };
  const canonical = { ...scan?.canonical, ...extra.canonical };
  const accepted = files.filter((file) => Object.hasOwn(imports, file));
  return {
    imports: Object.fromEntries(accepted.map((file) => [file, imports[file] ?? []])),
    canonical: Object.fromEntries(accepted.map((file) => [file, canonical[file]])),
  };
}
