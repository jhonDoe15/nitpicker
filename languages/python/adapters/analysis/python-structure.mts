import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { globMatcher } from '../../../../shared/paths/glob.mts';
import type { ExceptionEntry } from '../configuration/python-exceptions.mts';
import type { PythonFunctionEntry } from '../../ingest/typed/coverage-types.mts';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import type { ToolContext } from '../typed/context/tool-context-types.mts';
import { collectFileLimitFindings } from '../../../../shared/rules/file-limits.mts';
import { readStructureFindings } from '../../../../shared/function-reports/structure-report.mts';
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

const TOO_DEEP = 'too deeply nested';

function structureFailure(message: string): Error {
  return Object.assign(new Error(message), { rule: 'structure-failed' });
}

function measured(context: ToolContext, files: readonly string[]): ReturnType<typeof measure> {
  const report = (() => {
    try {
      return measure(context, files);
    } catch (error) {
      throw structureFailure(String(error));
    }
  })();
  const unmeasured = report.findings.find((finding) =>
    textOf(fieldOf(finding, 'message')).includes(TOO_DEEP),
  );
  if (unmeasured !== undefined) {
    throw structureFailure(
      `${textOf(fieldOf(unmeasured, 'file'))} is too deeply nested, so its functions cannot be measured: split the very long expression or data literal into smaller parts`,
    );
  }
  return report;
}

export function structure(context: ToolContext): void {
  const { files } = writeSourceListing(context);
  const { functions, classes } = measured(context, files);
  writeFileSync(path.join(context.reportRoot, STRUCTURE_REPORT), JSON.stringify(functions));
  writeFileSync(path.join(context.reportRoot, CLASSES_REPORT), JSON.stringify(classes));
}

export function readPythonStructureFindings(
  reportRoot: string,
  projectRoot: string,
): IngestedFinding[] {
  return readStructureFindings(reportRoot, projectRoot, {
    textOf: functionText,
    hints: STRUCTURE_HINTS,
    numberedAmongSameSource: true,
  });
}

const parseFunctions: (text: string) => readonly PythonFunctionEntry[] = JSON.parse;

export function readPythonFunctions(reportRoot: string): readonly PythonFunctionEntry[] {
  const report = path.join(reportRoot, STRUCTURE_REPORT);
  return existsSync(report) ? parseFunctions(readFileSync(report, 'utf8')) : [];
}

type FileLimitOptions = {
  fileLimits?: Readonly<Record<string, unknown>> | undefined;
  exclude?: readonly string[] | undefined;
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
