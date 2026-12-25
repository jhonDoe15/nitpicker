const HEADER = { schemaVersion: 1, engine: { name: 'nitpicker-engine', version: '0.0.0' } };
const HAND_BACK_RULE = '_HandBack';
const REASONS: ReadonlyMap<unknown, string> = new Map([
  ['!parse', 'unparsed'],
  ['!types', 'no-types'],
]);

type Row = readonly unknown[];
type JavaFinding = Readonly<Record<string, unknown>>;

function notAnswered(file: unknown, rules: unknown): object {
  return { file, rules: String(rules).split(','), reason: 'not-answered' };
}

function handBackOf([file, rule, , , message]: Row): object {
  const reason = REASONS.get(rule);
  return reason === undefined
    ? notAnswered(file, message)
    : { file, rules: ['*'], reason, detail: message };
}

function findingOf(row: Row): object {
  const [file, rule, line, column, message, endLine, endColumn, conditions, fix, suggestions] = row;
  const data = { conditions, fix, suggestions };
  return { file, rule, line, column, message, endLine, endColumn, data };
}

function isHandedBack([, rule]: Row): boolean {
  return rule === HAND_BACK_RULE || REASONS.has(rule);
}

export function lintReport(rows: readonly Row[]): object {
  return {
    ...HEADER,
    command: 'typescript-lint',
    findings: rows.filter((row) => !isHandedBack(row)).map(findingOf),
    handBacks: rows.filter(isHandedBack).map(handBackOf),
  };
}

export type JavaRun = {
  readonly findings?: readonly JavaFinding[];
  readonly unparsed?: readonly string[];
  readonly files?: number;
};

export function javaReportWith({ findings = [], unparsed = [], files = 0 }: JavaRun): object {
  const handedBack = findings.filter((finding) => finding['rule'] === HAND_BACK_RULE);
  return {
    ...HEADER,
    command: 'java',
    files,
    findings: findings
      .filter((finding) => finding['rule'] !== HAND_BACK_RULE)
      .map(({ file, rule, line, column, message, ...data }) => ({
        ...{ file, rule, line, column, message },
        data,
      })),
    handBacks: [
      ...unparsed.map((file) => ({ file, rules: ['*'], reason: 'unparsed' })),
      ...handedBack.map(({ file, message }) => notAnswered(file, message)),
    ],
  };
}
