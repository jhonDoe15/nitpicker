import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import { globMatcher } from '../typed/runner/exception-views.mts';
import type { ExceptionEntry } from '../configuration/python-exceptions.mts';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import type { ToolContext } from '../typed/context/tool-context-types.mts';
import { collectFileLimitFindings, readStructureFindings } from './typed/shared-views.mts';
import { projectFilesUnder } from '../../../../shared/project-files/project-files.mts';
import { measure } from './engine/python-engine.mts';
import { functionText, testFileMatcher, writeSourceListing } from './python-sources.mts';
import { isGeneratedPython } from '../../libraries/generated-files.mts';
export const STRUCTURE_REPORT = 'structure.json';
export const CLASSES_REPORT = 'classes.json';
const STRUCTURE_HINTS = {
  maxControlNesting:
    'An if/elif chain counts as one level; use match, a dict lookup or a helper function for what nests inside a branch.',
};

export function structure(context: ToolContext): void {
  const { files } = writeSourceListing(context);
  try {
    const report = measure(context, files);
    writeFileSync(
      path.join(context.reportRoot, STRUCTURE_REPORT),
      JSON.stringify(report.functions),
    );
    writeFileSync(path.join(context.reportRoot, CLASSES_REPORT), JSON.stringify(report.classes));
    writeFileSync(
      path.join(context.reportRoot, 'python-skipped.json'),
      JSON.stringify(report.findings),
    );
  } catch (error) {
    throw Object.assign(new Error(String(error)), { rule: 'structure-failed' });
  }
}

export function readPythonStructureFindings(
  reportRoot: string,
  projectRoot: string,
): IngestedFinding[] {
  const skipped = path.join(reportRoot, 'python-skipped.json');
  const findings: unknown[] = existsSync(skipped) ? JSON.parse(readFileSync(skipped, 'utf8')) : [];
  const failures = findings.map((finding) => ({
    tool: 'python-rules',
    rule: 'rules-skipped',
    identity: 'rules-skipped',
    path: textOf(fieldOf(finding, 'file')),
    message: textOf(fieldOf(finding, 'message')),
    classification: 'tool-error',
  }));
  return [
    ...failures,
    ...readStructureFindings(reportRoot, projectRoot, {
      textOf: functionText,
      hints: STRUCTURE_HINTS,
      numberedAmongSameSource: true,
    }),
  ];
}

export function readPythonFunctions(reportRoot: string): unknown {
  const report = path.join(reportRoot, STRUCTURE_REPORT);
  return existsSync(report) ? parseJson(readFileSync(report, 'utf8')) : [];
}

type FileLimitOptions = {
  fileLimits: Readonly<Record<string, unknown>>;
  exclude?: readonly string[];
  exceptions?: readonly ExceptionEntry[];
};

const SKIPPED_DIRECTORIES = new Set([
  '__pycache__',
  'venv',
  'env',
  'migrations',
  'node_modules',
  'site-packages',
  'build',
  'dist',
]);

function pythonFiles(projectRoot: string): string[] {
  return projectFilesUnder(projectRoot, {
    skipDirectory: (_, entry) => entry.name.startsWith('.') || SKIPPED_DIRECTORIES.has(entry.name),
  })
    .filter((file) => file.endsWith('.py'))
    .map((file) => path.relative(projectRoot, file).split(path.sep).join('/'));
}

export function pythonFileLimitFindings(
  projectRoot: string,
  { fileLimits, exclude = [], exceptions = [] }: FileLimitOptions,
): IngestedFinding[] {
  const excluders = exclude.map((glob) => globMatcher(glob));
  const isTest = testFileMatcher(projectRoot);
  const entries = pythonFiles(projectRoot)
    .filter((file) => !excluders.some((matcher) => matcher.test(file)))
    .filter((file) => !isGeneratedPython(projectRoot, file))
    .map((file) => ({
      path: file,
      kind: isTest(file) ? 'test' : 'source',
      countsInFolder: path.posix.basename(file) !== '__init__.py',
    }));
  return collectFileLimitFindings(projectRoot, entries, {
    analyzerName: 'structure',
    thresholds: fileLimits,
    exceptions,
  });
}
