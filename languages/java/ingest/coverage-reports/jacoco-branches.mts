import type { JavaFinding } from '../../adapters/typed/java-values.mts';
import { MINIMUM_BRANCH_COVERAGE } from '../../../../shared/policy.mts';
import { branchCoverageFindings } from '../../../../shared/rules/test-quality/branch-coverage.mts';
import { enclosingFunctionName } from '../../../../shared/rules/finding-parts.mts';
import {
  hashIdentity,
  normalizeReportPath,
  type XmlElement,
  childrenNamed,
  parseXml,
} from '../../../../shared/ingest/report-records.mts';
import { listOf, textOf } from '../../../../shared/values/readers.mts';
import { formatAgnosticText } from '../../../../shared/source-text/format-tokens.mts';
import {
  isCompilerGeneratedBranchLine,
  libraryBranchCount,
  libraryCalls,
  suspensionCall,
} from './kotlin-branches.mts';
import { appendAll } from '../../../../shared/lists/lists.mts';

type BranchOptions = {
  readonly tool?: string;
  readonly minimum?: number;
  readonly sourceRoot?: unknown;
  readonly functions?: readonly unknown[];
  readonly units?: (file: string, text: string) => unknown;
  readonly locate?: (packageName: string, fileName: string) => unknown;
  readonly sourceText?: (file: string) => unknown;
};
type BranchRun = {
  readonly options: BranchOptions;
  readonly tool: string;
  readonly minimum: number;
};
type SourceLines = { readonly path: string; readonly lines: readonly string[] };
type MeasuredLine = {
  readonly covered: number;
  readonly total: number;
  readonly number: number;
  readonly written: string;
  readonly source: string;
};
type FileRun = { readonly tool: string; readonly minimum: number; readonly functions: unknown[] };
type LineBranch = {
  readonly path: string;
  readonly key: unknown;
  readonly percent: number;
  readonly line: number;
  readonly arms?: string[];
};

const INLINED_HINT =
  ', which is inlined from the standard library (pass null to take its null arm)';

export function ingestJacocoBranches(
  xml: string,
  options: BranchOptions = {},
): { findings: JavaFinding[] } {
  const report = parseXml(xml);
  if (report.name !== 'report') {
    throw new TypeError('JaCoCo report root element must be <report>');
  }
  const tool = options.tool ?? 'jacoco';
  const minimum = options.minimum ?? MINIMUM_BRANCH_COVERAGE;
  const findings: JavaFinding[] = [];
  for (const pkg of childrenNamed(report, 'package')) {
    for (const sourcefile of childrenNamed(pkg, 'sourcefile')) {
      appendAll(findings, sourcefileFindings(sourcefile, pkg, { options, tool, minimum }));
    }
  }
  return { findings };
}

function nameOf(element: XmlElement): string {
  return element.attrs['name'] ?? '';
}

function knownFunctions(options: BranchOptions, filePath: string, text: string): unknown[] {
  return [...(options.functions ?? []), ...listOf(options.units?.(filePath, text))];
}

function sourcefileFindings(
  sourcefile: XmlElement,
  pkg: XmlElement,
  { options, tool, minimum }: BranchRun,
): readonly JavaFinding[] {
  const filePath = locateSource(nameOf(pkg), nameOf(sourcefile), options);
  const text: unknown = filePath === undefined ? undefined : options.sourceText?.(filePath);
  if (filePath === undefined || typeof text !== 'string') {
    return unresolvedKotlinFinding(sourcefile, pkg, tool);
  }
  return fileFindings(
    sourcefile,
    { path: filePath, lines: text.split(/\r?\n/u) },
    { tool, minimum, functions: knownFunctions(options, filePath, text) },
  );
}

function locateSource(
  packageName: string,
  fileName: string,
  options: BranchOptions,
): string | undefined {
  const located: unknown =
    options.locate === undefined
      ? normalizeReportPath(
          [textOf(options.sourceRoot ?? ''), packageName, fileName]
            .filter((part) => part !== '')
            .join('/'),
        )
      : options.locate(packageName, fileName);
  return typeof located === 'string' ? located : undefined;
}

function unresolvedKotlinFinding(
  sourcefile: XmlElement,
  pkg: XmlElement,
  tool: string,
): JavaFinding[] {
  const name = nameOf(sourcefile);
  const packageName = nameOf(pkg);
  const missed = childrenNamed(sourcefile, 'line').reduce(
    (sum, line) => sum + (Number.parseInt(line.attrs['mb'] ?? '', 10) || 0),
    0,
  );
  if (!name.endsWith('.kt') || missed === 0 || /^kotlinx?(\/|$)/u.test(packageName)) {
    return [];
  }
  const normalized = normalizeReportPath(`${packageName}/${name}`);
  return [
    {
      tool,
      rule: 'branch-source-not-found',
      path: normalized ?? name,
      identity: 'branch-source-not-found',
      message: `Source file not found, so its ${String(missed)} missed branches are not checked. Put it under a Kotlin source root and declare its package`,
      classification: 'descriptive',
    },
  ];
}

function fileFindings(
  sourcefile: XmlElement,
  file: SourceLines,
  run: FileRun,
): readonly JavaFinding[] {
  const branches = childrenNamed(sourcefile, 'line')
    .map((line) => lineBranch(line, file))
    .filter((branch) => branch !== undefined)
    .map((branch) => {
      const symbol = enclosingFunctionName(run.functions, branch.path, branch.line);
      return { ...branch, symbol };
    });
  return branchCoverageFindings(branches, {
    tool: run.tool,
    minimum: run.minimum,
    identify: (key, occurrence) => (occurrence === 1 ? key : `${key}#${String(occurrence)}`),
  });
}

function measuredLine(line: XmlElement, sourceLines: readonly string[]): MeasuredLine | undefined {
  const missed = Number.parseInt(line.attrs['mb'] ?? '', 10);
  const covered = Number.parseInt(line.attrs['cb'] ?? '', 10);
  const number = Number.parseInt(line.attrs['nr'] ?? '', 10);
  const total = missed + covered;
  const written = sourceLines[number - 1] ?? '';
  const source = written.trim().replaceAll(/\s+/gu, ' ');
  return total > 0 && Number.isInteger(number) && source !== ''
    ? { covered, total, number, written, source }
    : undefined;
}

function lineBranch(
  line: XmlElement,
  { path: filePath, lines: sourceLines }: SourceLines,
): LineBranch | undefined {
  const measured = measuredLine(line, sourceLines);
  if (measured === undefined) {
    return undefined;
  }
  const { covered, total, number, written, source } = measured;
  const kotlin = filePath.endsWith('.kt');
  if (kotlin && (isCompilerGeneratedBranchLine(source) || libraryBranchCount(source) === total)) {
    return undefined;
  }
  const arm = kotlin ? generatedArm(source) : undefined;
  return {
    path: filePath,
    key: hashIdentity('branch-source', [formatAgnosticText(written, filePath)]),
    percent: (covered / total) * 100,
    line: number,
    ...(arm === undefined ? {} : { arms: [arm] }),
  };
}

function generatedArm(source: string): string | undefined {
  const suspension = suspensionCall(source);
  if (suspension !== undefined) {
    return `${textOf(suspension)} suspending (move the call to its own line if no branch of yours is untested)`;
  }
  const [library] = listOf(libraryCalls(source));
  return library === undefined
    ? undefined
    : `a branch of this line or of ${textOf(library)}${INLINED_HINT}`;
}
