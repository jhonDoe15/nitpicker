import { fieldOf, fieldsOf, listOf, textOf, textsOf, type Fields } from '../../values/readers.mts';

const HAND_BACK_RULE = '_HandBack';
const PARSE_FAILURE_RULE = '!parse';
const NO_TYPES_RULE = '!types';
const SCHEMA_VERSION = 1;
const UNPARSED = 'unparsed';
const NOT_ANSWERED = 'not-answered';
const REQUIRED_CELLS = 5;

type HandBack = {
  readonly file: string;
  readonly rules: readonly string[];
  readonly reason: string;
  readonly detail: string | undefined;
};

const REPORT_ONLY = new Set(['schemaVersion', 'engine', 'command', 'handBacks']);

/** Whether the engine wrote its findings report (`spec/engine-report.schema.json`). */
export function isEngineReport(value: unknown): boolean {
  const version = fieldOf(value, 'schemaVersion');
  if (version === undefined) {
    return false;
  }
  if (version !== SCHEMA_VERSION) {
    throw new TypeError(
      `nitpicker-engine wrote a report of schemaVersion ${textOf(version)}, not ${String(SCHEMA_VERSION)}`,
    );
  }
  return true;
}

function requireReport(value: unknown): void {
  if (!isEngineReport(value)) {
    throw new TypeError('nitpicker-engine wrote no findings report');
  }
}

function handBacksOf(report: unknown): HandBack[] {
  return listOf(fieldOf(report, 'handBacks')).map((entry) => {
    const detail = fieldOf(entry, 'detail');
    return {
      file: textOf(fieldOf(entry, 'file')),
      rules: textsOf(fieldOf(entry, 'rules')),
      reason: textOf(fieldOf(entry, 'reason')),
      detail: typeof detail === 'string' ? detail : undefined,
    };
  });
}

function handBackRow({ file, rules, reason, detail }: HandBack): unknown[] {
  if (reason === NOT_ANSWERED) {
    return [file, HAND_BACK_RULE, 1, 1, rules.join(',')];
  }
  const marker = reason === UNPARSED ? PARSE_FAILURE_RULE : NO_TYPES_RULE;
  return [file, marker, 1, 1, detail ?? reason];
}

function lintRow(finding: unknown): unknown[] {
  const data = fieldOf(finding, 'data');
  const cells = [
    fieldOf(finding, 'file'),
    fieldOf(finding, 'rule'),
    fieldOf(finding, 'line'),
    fieldOf(finding, 'column'),
    fieldOf(finding, 'message'),
    fieldOf(finding, 'endLine'),
    fieldOf(finding, 'endColumn'),
    fieldOf(data, 'conditions'),
    fieldOf(data, 'fix'),
    fieldOf(data, 'suggestions'),
    fieldOf(data, 'silencedOver'),
  ];
  const last = cells.findLastIndex((cell) => (cell ?? undefined) !== undefined);
  return cells.slice(0, Math.max(REQUIRED_CELLS, last + 1));
}

/** The rows of a `typescript-lint` report: one per finding, then a marker row per file handed back. */
export function lintRows(report: unknown): unknown[][] {
  requireReport(report);
  return [
    ...listOf(fieldOf(report, 'findings')).map(lintRow),
    ...handBacksOf(report).map(handBackRow),
  ];
}

function javaFinding(finding: unknown): Fields {
  const { file, line, column, rule, message, endLine, endColumn } = fieldsOf(finding);
  const end = endLine === undefined ? {} : { endLine, endColumn };
  return { file, line, column, rule, message, ...end, ...fieldsOf(fieldOf(finding, 'data')) };
}

/**
 * The report of a Java run as nitpicker's Java steps read it: findings with their `data` fields on the finding, a
 * `_HandBack` row per file with rules not answered there, and the files the engine could not read in
 * `syntaxErrorFiles`.
 */
export function javaReport(report: unknown): unknown {
  requireReport(report);
  const handBacks = handBacksOf(report);
  const unread = handBacks.filter(({ reason }) => reason === UNPARSED).map(({ file }) => file);
  const notAnswered = handBacks
    .filter(({ reason }) => reason === NOT_ANSWERED)
    .map(handBackRow)
    .map(([file, rule, line, column, message]) => ({ file, rule, line, column, message }));
  const rest = Object.entries(fieldsOf(report)).filter(([key]) => !REPORT_ONLY.has(key));
  return {
    ...Object.fromEntries(rest),
    syntaxErrorFiles: unread,
    findings: [...listOf(fieldOf(report, 'findings')).map(javaFinding), ...notAnswered],
  };
}
