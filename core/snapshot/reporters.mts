import { projectLine, scopeLine } from '../scope/scope-findings.mts';
import { renderSnapshotSarifReport as sarifOf } from '../diff/reporting/sarif.mts';
import {
  type ReferenceLinks,
  type ReportFile,
  clearLogs,
  clearReports,
  json,
  jsonItems,
  linePieces,
  writeReports,
} from '../diff/reporting/reporters.mts';
import { quickLines, stagedLines } from '../quick/summary.mts';
import { junitRunProfile } from '../quick/report-formats.mts';
import { toolErrorHelpLine } from '../../shared/messages/troubleshooting.mts';
import { partialRunLines as partialLinesOf } from '../diff/reporting/partial-run/partial-run.mts';
import { ruleReferenceLines as referenceLinesOf } from '../diff/reporting/text.mts';
import { helpLinkedEntries } from '../diff/reporting/report-model.mts';
import { noteSectionLines } from '../diff/reporting/format/notes.mts';
import {
  CODE_QUALITY_REPORT_FILE_NAME as codeQualityFile,
  eachCodeQualityIssue,
} from '../diff/reporting/format/codequality.mts';

import {
  cleanLine,
  isActiveSnapshotTool,
  splitTools,
} from '../diff/reporting/console/tool-table.mts';
import { renderSnapshotConsole } from '../diff/reporting/summary.mts';

import { textOf } from '../../shared/values/readers.mts';
import {
  findingSectionLines,
  prioritySectionLines,
  ruleFilterSection,
  toolErrorSectionLines,
} from '../diff/reporting/console/text-sections.mts';
import { appendAll } from '../../shared/lists/lists.mts';

type ConsoleOptions = {
  readonly diagnosticsPath: string;
  readonly color: boolean;
  readonly details: boolean;
  readonly projectRoot: string;
};

type ReportFinding = {
  readonly tool?: unknown;
  readonly rule?: unknown;
  readonly path?: unknown;
  readonly message?: unknown;
  readonly snapshot?: unknown;
  readonly classification?: unknown;
  readonly location?: { readonly line?: unknown } | undefined;
};

type ToolCount = {
  readonly name: unknown;
  readonly total: unknown;
  readonly enforceable: number;
  readonly descriptive: unknown;
};

type SnapshotSummary = {
  readonly overallStatus: unknown;
  readonly tools: readonly ToolCount[];
  readonly elapsedMs: number;
};

export type SnapshotReport = {
  readonly summary: SnapshotSummary;
  readonly findings: readonly ReportFinding[];
  readonly toolErrors: readonly ReportFinding[];
  readonly notes?: readonly ReportFinding[];
};

type SnapshotFile = ReportFile<SnapshotReport>;

const SNAPSHOT_REPORTS: readonly SnapshotFile[] = [
  { name: 'summary.json', render: (report) => json(report.summary) },
  {
    name: 'findings.json',
    render: (report, { reference }) => jsonItems(helpLinkedEntries(report.findings, reference)),
  },
  { name: 'tool-errors.json', render: (report) => json(report.toolErrors) },
  {
    name: 'report.txt',
    render: (report, { reference }) => linePieces(textReportLines(report, reference)),
  },
  { name: 'report.junit.xml', render: (report) => renderJunitReport(report) },
  { name: 'report.sarif', render: sarifOf },
  {
    name: codeQualityFile,
    render: (report, options) => jsonItems(eachCodeQualityIssue(report.findings, options)),
  },
];

export const SNAPSHOT_REPORT_FILE_NAMES = SNAPSHOT_REPORTS.map(({ name }) => name);

export function clearSnapshotReports(outputRoot: string): void {
  clearReports(outputRoot, SNAPSHOT_REPORT_FILE_NAMES);
  clearLogs(outputRoot);
}

export function writeSnapshotReports(
  outputRoot: string,
  report: SnapshotReport,
  {
    projectPath,
    repositoryRoot,
  }: { readonly projectPath?: string; readonly repositoryRoot?: string } = {},
): void {
  writeReports(outputRoot, SNAPSHOT_REPORTS, { report, options: { projectPath, repositoryRoot } });
}

export function renderSnapshotConsoleSummary(
  report: SnapshotReport,
  options: ConsoleOptions,
): string {
  return renderSnapshotConsole(report, options);
}

function textReportLines(report: SnapshotReport, reference: ReferenceLinks): string[] {
  const enforceable = report.findings.filter((finding) => finding.classification === 'enforceable');
  const descriptive = report.findings.filter((finding) => finding.classification === 'descriptive');
  const lines = [
    'Nitpicker quality snapshot',
    ...projectLine(report.summary),
    ...stagedLines(report.summary),
    `Status: ${textOf(report.summary.overallStatus)}`,
    ...scopeLine(report.summary),
    `Enforceable findings: ${String(enforceable.length)}`,
    `Descriptive findings: ${String(descriptive.length)}`,
    `Tool errors: ${String(report.toolErrors.length)}`,
    ...partialLinesOf(report.summary),
    ...quickLines(report.summary),
  ];

  appendToolCountSection(lines, report.summary.tools);
  appendAll(lines, prioritySectionLines('Enforceable findings', enforceable));
  appendAll(lines, findingSectionLines('Descriptive findings', descriptive));
  appendAll(lines, referenceLinesOf(report.findings, reference));
  appendAll(lines, toolErrorSectionLines(report.toolErrors));
  const help = toolErrorHelpLine(report.toolErrors.map(({ message }) => message));
  if (help !== undefined) {
    lines.push(help);
  }
  appendAll(lines, noteSectionLines(report.notes));
  return lines;
}

export function renderRuleFilterSection(
  report: SnapshotReport,
  ruleFilters: readonly string[],
): string {
  return ruleFilterSection(ruleFilters, [['  Matching', report.findings]]);
}

function renderJunitReport(report: SnapshotReport): string {
  const failures =
    report.summary.tools.filter((tool) => tool.enforceable > 0).length + report.toolErrors.length;
  const testCases = report.summary.tools.map((tool) =>
    tool.enforceable > 0
      ? `  <testcase classname="quality.snapshot" name="${escapeXml(tool.name)}" time="0"><failure message="${String(tool.enforceable)} enforceable findings"></failure></testcase>`
      : `  <testcase classname="quality.snapshot" name="${escapeXml(tool.name)}" time="0"></testcase>`,
  );
  for (const error of report.toolErrors) {
    testCases.push(
      `  <testcase classname="quality.snapshot" name="${escapeXml(`${textOf(error.tool)}:${textOf(error.snapshot)}`)}" time="0"><failure message="${escapeXml(error.message)}">${escapeXml(error.message)}</failure></testcase>`,
    );
  }
  const profile = junitRunProfile(report.summary, 'quality.snapshot', escapeXml);
  appendAll(testCases, profile.skippedCases);
  if (testCases.length === 0) {
    testCases.push(
      '  <testcase classname="quality.snapshot" name="framework" time="0"></testcase>',
    );
  }
  const tests = testCases.length;
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<testsuite name="quality.snapshot" tests="${String(tests)}" failures="${String(failures)}" errors="0"${profile.skippedAttribute} time="${(report.summary.elapsedMs / 1000).toFixed(3)}">`,
    ...profile.propertyLines,
    ...testCases,
    '</testsuite>',
    '',
  ].join('\n');
}

function appendToolCountSection(lines: string[], tools: readonly ToolCount[]): void {
  if (tools.length === 0) {
    lines.push('Analyzers: none configured');
    return;
  }
  const { active, clean } = splitTools(tools, isActiveSnapshotTool);
  lines.push('', 'Per-tool counts:');
  for (const tool of active) {
    lines.push(
      `${textOf(tool.name)}: total=${textOf(tool.total)} enforceable=${String(tool.enforceable)} ` +
        `descriptive=${textOf(tool.descriptive)}`,
    );
  }
  if (clean > 0) {
    lines.push(cleanLine(clean));
  }
}

function escapeXml(value: unknown): string {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&apos;');
}
