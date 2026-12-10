import path from 'node:path';
import { areaCounts, areaOf } from '../format/rule-groups/finding-areas.mts';
import { foldMutants as folded } from '../format/mutants.mts';
import { inPriorityOrder } from '../format/rule-groups/finding-order.mts';
import { printable } from '../format/text.mts';
import { heldFindingsOf as heldFindings, withHelpLinks } from '../report-model.mts';
import { errorHeadline as headlineOf, withoutSkipNotices as withoutSkips } from '../summary.mts';
import { withoutExceptionRoute } from '../../../../shared/messages/exception-sentence.mts';
import type { ReportData, ReportEntry } from '../../../../shared/values/findings.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { findingLabeler, labelCounts } from '../../../labels/finding-labels.mts';

type JsonReport = {
  readonly summary: unknown;
  readonly toolErrors: readonly ReportEntry[];
  readonly notes?: readonly ReportEntry[] | undefined;
};

type ComparisonJson = {
  readonly report: ReportData;
  readonly base: { readonly baseRef: unknown; readonly source: unknown };
  readonly outputRoot: string;
  readonly gateExitCode: number;
  readonly exitCode: number;
};

type SnapshotJson = {
  readonly report: JsonReport & { readonly findings: readonly ReportEntry[] };
  readonly outputRoot: string;
  readonly exitCode: number;
};

type JsonRequest = {
  readonly mode: string;
  readonly modeFields: object;
  readonly findings: readonly ReportEntry[];
  readonly held?: number;
  readonly report: JsonReport;
  readonly outputRoot: string;
  readonly gateExitCode: number;
  readonly exitCode: number;
};

const countsByArea: (findings: readonly ReportEntry[]) => ReadonlyMap<unknown, unknown> =
  areaCounts;
const printed: (value: unknown) => string = printable;
const withoutRoute: (message: string) => string = withoutExceptionRoute;

const STATUS_OF_EXIT_CODE = ['passed', 'failed', 'error'];
const labelsOf = findingLabeler({ areaOf });

export function comparisonJson({
  report,
  base,
  outputRoot,
  gateExitCode,
  exitCode,
}: ComparisonJson): string {
  return renderJson({
    mode: 'diff',
    modeFields: {
      base: { ref: base.baseRef, source: base.source },
      ...(report.summary['noChanges'] === true ? { noChanges: true } : {}),
      ...(report.summary['skippedAll'] === true ? { skippedAll: true } : {}),
      ...skippedField(report.summary['skippedAnalyzers']),
    },
    findings: report.newFindings,
    held: heldFindings(report).length,
    report,
    outputRoot,
    gateExitCode,
    exitCode,
  });
}

function skippedField(skippedAnalyzers: unknown): object {
  return Array.isArray(skippedAnalyzers) && skippedAnalyzers.length > 0 ? { skippedAnalyzers } : {};
}

export function snapshotJson({ report, outputRoot, exitCode }: SnapshotJson): string {
  return renderJson({
    mode: 'all',
    modeFields: {},
    findings: report.findings,
    report,
    outputRoot,
    gateExitCode: exitCode,
    exitCode,
  });
}

function renderJson({
  mode,
  modeFields,
  findings,
  held,
  report,
  outputRoot,
  gateExitCode,
  exitCode,
}: JsonRequest): string {
  const failing = findings.filter(({ classification }) => classification === 'enforceable');
  const partialRun = fieldOf(report.summary, 'partialRun');
  const output = {
    mode,
    status: STATUS_OF_EXIT_CODE[gateExitCode],
    exitCode,
    ...modeFields,
    counts: {
      failing: failing.length,
      byArea: Object.fromEntries(
        [...countsByArea(failing)].map(([area, count]) => [textOf(area), count]),
      ),
      byLabel: labelCounts(failing.map((finding) => ({ labels: labelsOf(finding) }))),
      reportOnly: findings.length - failing.length,
      ...(held === undefined ? {} : { held }),
    },
    findings: withHelpLinks(folded(inPriorityOrder(failing))).map(findingEntry),
    toolErrors: withoutSkips(report.toolErrors).map(toolErrorEntry),
    ...notesField(report.notes),
    ...(partialRun === undefined
      ? {}
      : {
          partialRun: {
            ran: fieldOf(partialRun, 'ran'),
            skipped: fieldOf(partialRun, 'skipped'),
          },
        }),
    ...labelsField(fieldOf(report.summary, 'labels')),
    reports: path.resolve(outputRoot),
  };
  return `${JSON.stringify(output)}\n`;
}

function notesField(notes: readonly ReportEntry[] = []): object {
  return notes.length === 0
    ? {}
    : {
        notes: notes.map(({ tool, message }) => ({ tool: textOf(tool), message: textOf(message) })),
      };
}

function labelsField(labels: unknown): object {
  return labels === undefined
    ? {}
    : { labels: { selected: fieldOf(labels, 'selected'), hidden: fieldOf(labels, 'hidden') } };
}

function present(name: string, value: unknown): object {
  return value === undefined ? {} : { [name]: value };
}

function findingEntry(finding: ReportEntry): object {
  const { tool, rule, location, exception, exceptionList } = finding;
  const message = printed(finding.message);
  return {
    tool,
    rule,
    path: finding.path,
    ...present('line', fieldOf(location, 'line')),
    ...present('column', fieldOf(location, 'column')),
    message: exception === undefined ? message : withoutRoute(message),
    labels: [...labelsOf(finding)],
    ...present('allowedForm', finding['allowedForm']),
    ...present('exception', exception),
    ...present('exceptionList', exceptionList === 'exceptions' ? undefined : exceptionList),
    ...present('helpUri', finding['helpUri']),
    ...(finding['folded'] === true ? { folded: true } : {}),
  };
}

function toolErrorEntry(error: ReportEntry): object {
  const [firstLine] = String(error.message).split('\n');
  const headline = printed(error.rule === undefined ? headlineOf(error.message) : firstLine);
  return {
    tool: error.tool,
    ...present('snapshot', error.snapshot),
    ...present('rule', error.rule),
    headline: headline === '' ? `${textOf(error.tool)} failed with no message` : headline,
  };
}
