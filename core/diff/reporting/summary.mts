import { heldSummaryLines } from './format/held-findings.mts';
import { noteSummaryLines } from './format/notes.mts';
import { singleLine } from './format/text.mts';
import { designNoteLines } from './format/design-notes.mts';
import { areaCountLine } from './format/rule-groups/finding-areas.mts';
import { type PlaceOptions, lengthOf, placeLines } from './format/places/place-lines.mts';
import { showCommandOf } from './format/places/rest/show-command.mts';
import { inPriorityOrder } from './format/rule-groups/finding-order.mts';
import { foldStyle } from './format/rule-groups/style-fold.mts';
import { reviewSummaryLines } from './review/notices.mts';
import { quickLines } from '../../quick/summary.mts';
import { scopeLine } from '../../scope/scope-findings.mts';
import { partialRunLines } from './partial-run/partial-run.mts';
import { labelCountLine } from '../../labels/label-filter.mts';
import { skippedLines, unaffectedLine } from '../skipping/lines.mts';
import { snapshotToolLines } from './console/snapshot-tools.mts';
import { failingTestLines } from './failing-tests/failing-tests.mts';
import {
  ANSI,
  pluralize,
  splitToolErrors,
  style,
  toolErrorSummaryLines,
} from './console/tool-errors.mts';

export { errorHeadline, pluralize, withoutSkipNotices } from './console/tool-errors.mts';
import type { ReportData, ReportEntry } from '../../../shared/values/findings.mts';
import { fieldOf, textOf } from '../../../shared/values/readers.mts';
import { addToGroup, appendAll } from '../../../shared/lists/lists.mts';
import { present } from '../../../shared/near-duplicates/tree/nodes.mts';

type ConsoleOptions = {
  readonly color: boolean;
  readonly details: boolean;
  readonly length?: 'short' | 'whole';
  readonly diagnosticsPath?: unknown;
  readonly projectRoot?: string | undefined;
};

type GateOptions = {
  readonly color: boolean;
  readonly diagnosticsPath: string;
  readonly snapshot: boolean;
};

type ViolationSummary = {
  readonly violations: readonly ReportEntry[];
  readonly incomplete: boolean;
  readonly testsFail: boolean;
  readonly snapshot: boolean;
};

const oneLine: (value: unknown) => string = singleLine;
const quickLinesOf: (summary: unknown) => readonly string[] = quickLines;
const scopeLinesOf: (summary: unknown) => readonly string[] = scopeLine;
const skippedLinesOf: (summary: unknown) => readonly string[] = skippedLines;
const unaffected: (summary: unknown, names: unknown) => string = unaffectedLine;
const analyzerLines: (tools: unknown) => readonly string[] = snapshotToolLines;

const SHORT_SHA_LENGTH = 12;
const FINDING = 'finding';
const SUMMARY_LENGTH = 8000;
const SHORTEST_FINDINGS = 3000;

export function renderSnapshotConsole(
  report: Pick<ReportData, 'summary' | 'toolErrors'> & {
    readonly findings: readonly ReportEntry[];
  },
  options: ConsoleOptions,
): string {
  const { findings, summary, toolErrors } = report;
  return renderGateSummary(
    {
      summary,
      toolErrors,
      newFindings: findings,
      unchangedFindings: [],
      resolvedFindings: [],
      changedMetrics: [],
      notes: [],
    },
    { ...options, snapshot: true },
  );
}

export function renderConsoleSummary(report: ReportData, options: ConsoleOptions): string {
  const skippedAll = fieldOf(report.summary, 'skippedAll') === true;
  if (fieldOf(report.summary, 'noChanges') !== true && !skippedAll) {
    return renderGateSummary(report, { ...options, snapshot: false });
  }
  const { requestedBaseRef, mergeBaseSha, skippedAnalyzers } = report.summary;
  const line = skippedAll
    ? `${unaffected(report.summary, skippedAnalyzers)}\n`
    : `No changes since ${textOf(requestedBaseRef)} (${textOf(mergeBaseSha).slice(0, SHORT_SHA_LENGTH)}); nothing to check.\n`;
  return report.toolErrors.length === 0
    ? line
    : `${line}${renderGateSummary(report, { ...options, snapshot: false })}`;
}

function gateHead(
  report: ReportData,
  { color, diagnosticsPath, snapshot }: GateOptions,
  failingTests: readonly ReportEntry[],
): string[] {
  const violations = report.newFindings.filter(
    ({ classification }) => classification === 'enforceable',
  );
  const hasFailures = violations.length > 0 || report.toolErrors.length > 0;
  return [
    '',
    style(
      snapshot ? 'Quality snapshot summary' : 'Quality gate summary',
      hasFailures ? [ANSI.bold, ANSI.red] : [ANSI.bold, ANSI.green],
      { color },
    ),
    ...scopeLinesOf(report.summary),
    ...failingTestLines(failingTests, {
      headline: (text) => failing(text, color),
      label: (tool) => style(textOf(tool), [ANSI.yellow], { color }),
      diagnosticsPath,
    }),
  ];
}

function renderGateSummary(
  report: ReportData,
  {
    color,
    details,
    length = 'short',
    diagnosticsPath: givenPath = 'reports/quality/diff/combined/report.txt',
    projectRoot,
    snapshot,
  }: ConsoleOptions & { readonly snapshot: boolean },
): string {
  const diagnosticsPath = textOf(givenPath);
  const violations = report.newFindings.filter(
    ({ classification }) => classification === 'enforceable',
  );
  const { failingTests, otherErrors } = splitToolErrors(report.toolErrors);
  const lines = gateHead(report, { color, diagnosticsPath, snapshot }, failingTests);
  const after = afterViolations(report, otherErrors, {
    color,
    details,
    diagnosticsPath,
    projectRoot,
    snapshot,
  });
  const taken = lengthOf([...lines, ...after]);
  appendViolationSummary(
    lines,
    {
      violations,
      incomplete: otherErrors.length > 0,
      testsFail: failingTests.length > 0,
      snapshot,
    },
    {
      color,
      details,
      labelCounts: labelCountLine(report.summary),
      foldStyle: snapshot && length === 'short' && fieldOf(report.summary, 'labels') === undefined,
      places: {
        budget: length === 'whole' ? Infinity : Math.max(SUMMARY_LENGTH - taken, SHORTEST_FINDINGS),
        showCommand: showCommandOf(diagnosticsPath, { snapshot, projectRoot }),
      },
    },
  );
  return `${appendAll(lines, after).join('\n')}\n`;
}

function afterViolations(
  report: ReportData,
  otherErrors: readonly ReportEntry[],
  {
    color,
    details,
    diagnosticsPath,
    projectRoot,
    snapshot,
  }: GateOptions & Pick<ConsoleOptions, 'details' | 'projectRoot'>,
): string[] {
  return [
    ...reviewSummaryLines(report.summary, (text) =>
      style(text, [ANSI.bold, ANSI.yellow], { color }),
    ),
    ...heldSummaryLines(report.unchangedFindings, { color, details, diagnosticsPath }),
    ...designNoteLines(report.newFindings, diagnosticsPath, { snapshot }),
    ...noteSummaryLines(report.notes).map((line) => style(line, [ANSI.dim], { color })),
    ...toolErrorSummaryLines(otherErrors, { color, projectRoot }),
    ...closingLines(report, { color, diagnosticsPath, snapshot }),
  ];
}

function closingLines(
  report: ReportData,
  { color, diagnosticsPath, snapshot }: GateOptions,
): string[] {
  const footer = [
    ...partialRunLines(report.summary),
    ...skippedLinesOf(report.summary),
    ...quickLinesOf(report.summary),
  ];
  return [
    ...(snapshot ? analyzerLines(report.summary['tools']) : []),
    ...footer.map((line) => style(line, [ANSI.bold, ANSI.yellow], { color })),
    style(`Full diagnostics: ${diagnosticsPath}`, [ANSI.dim], { color }),
  ];
}

function violationHeadline(
  { violations, incomplete, testsFail, snapshot }: ViolationSummary,
  color: boolean,
): string {
  const fresh = snapshot ? '' : 'new ';
  const noun = snapshot ? FINDING : 'violation';
  if (violations.length === 0 && incomplete) {
    return `No ${fresh}enforceable ${noun}s, but the run is incomplete:`;
  }
  if (violations.length === 0) {
    return testsFail
      ? `No ${fresh}enforceable ${noun}s in the checks that ran.`
      : style(`✓ No ${fresh}enforceable ${noun}s`, [ANSI.green], { color });
  }
  const total = violations.length;
  return failing(`✖ ${String(total)} ${fresh}enforceable ${pluralize(noun, total)}`, color);
}

function failing(text: string, color: boolean): string {
  return style(text, [ANSI.bold, ANSI.red], { color });
}

function appendViolationSummary(
  lines: string[],
  summary: ViolationSummary,
  {
    color,
    details,
    labelCounts,
    foldStyle: fold,
    places,
  }: {
    readonly color: boolean;
    readonly details: boolean;
    readonly labelCounts: readonly string[];
    readonly foldStyle: boolean;
    readonly places: Pick<PlaceOptions, 'budget' | 'showCommand'>;
  },
): void {
  const { violations } = summary;
  lines.push(violationHeadline(summary, color));
  const counts = areaCountLine(violations);
  if (counts !== undefined) {
    lines.push(`  by area: ${counts}`);
  }
  appendAll(lines, labelCounts);
  if (!details) {
    const { shown, lines: folded } = fold
      ? foldStyle(violations)
      : { shown: violations, lines: [] };
    appendAll(lines, [
      ...placeLines(shown, {
        ...places,
        label: (text) => style(text, [ANSI.yellow], { color }),
        heading: (text) => style(text, [ANSI.bold], { color }),
      }),
      ...folded,
    ]);
    return;
  }
  for (const group of groupRepeatedFindings(inPriorityOrder(violations))) {
    const finding = present(group[0]);
    lines.push(
      `  ${style(`${textOf(finding.tool)}/${textOf(finding.rule)}`, [ANSI.yellow], { color })} ${textOf(finding.path)}${describeLocations(group)}`,
      `    ${oneLine(finding.message)}`,
    );
  }
}

function groupRepeatedFindings(findings: readonly ReportEntry[]): ReportEntry[][] {
  const groups = new Map<string, ReportEntry[]>();
  for (const finding of findings) {
    const key = [finding.tool, finding.rule, finding.path, finding.message].join('\0');
    addToGroup(groups, key, finding);
  }
  return [...groups.values()];
}

function describeLocations(group: readonly ReportEntry[]): string {
  const lineNumbers = group.flatMap(({ location }) =>
    location === undefined ? [] : [fieldOf(location, 'line')],
  );
  if (group.length === 1) {
    return lineNumbers.length === 0 ? '' : `:${String(lineNumbers[0])}`;
  }
  const lineList = lineNumbers.length === group.length ? `, lines ${lineNumbers.join(', ')}` : '';
  return ` (${String(group.length)} times${lineList})`;
}
