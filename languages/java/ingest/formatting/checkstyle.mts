import {
  createIdentityCounter,
  hashIdentity as untypedHashIdentity,
  normalizeReportPath as untypedNormalizeReportPath,
  childrenNamed,
  parseXml,
  type XmlElement,
} from '../../../../shared/ingest/report-records.mts';
import type { JavaFinding } from '../../adapters/typed/java-values.mts';

type CheckstyleOptions = { readonly root?: string; readonly tool?: string };
type Attributes = XmlElement['attrs'];
type ParseErrors = Map<string, Set<string>>;

const identityCounter: () => (identity: string) => string = createIdentityCounter;
const hashIdentity: (prefix: string, parts: readonly string[]) => string = untypedHashIdentity;
const normalizeReportPath: (value: string, root: string | undefined) => string | undefined =
  untypedNormalizeReportPath;

const CHECKSTYLE = 'checkstyle';
const ERROR = 'error';
const ENFORCEABLE_SEVERITIES = new Set([ERROR, 'warning']);
const LINE_NUMBER = /\bline '?\d+'?/gu;
const CHECKER = 'com.puppycrawl.tools.checkstyle.Checker';
const PROCESSING_ERROR = 'processing-error';
const TRACE_BREAK = /\r?\n|\t|(?:&|\b)#x9;/u;
const CAUSE = /^Caused by: [\w.$]+(?:: (?<detail>.*))?$/u;
const POSITION = /^(?<line>\d+):(?<column>\d+): /u;
const MAX_CAUSE_LENGTH = 240;
const JAVADOC_PARSE = 'JavadocParse';
const JAVADOC_PARSE_ERROR = /^Javadoc comment at column \d+ has parse error\b/u;

export function ingestCheckstyle(
  xml: string,
  options: CheckstyleOptions = {},
): { findings: JavaFinding[] } {
  const report = parseXml(xml);
  if (report.name !== CHECKSTYLE) {
    throw new TypeError('Checkstyle report root element must be <checkstyle>');
  }
  const parseErrors: ParseErrors = new Map();
  const findings = childrenNamed(report, 'file').flatMap((file) =>
    fileFindings(file, options, parseErrors),
  );
  return { findings };
}

function nonEmpty(value: string | undefined, fallback: string): string {
  return value === undefined || value === '' ? fallback : value;
}

function errorLocation(attrs: Attributes): { location?: { line: number; column?: number } } {
  const line = Number.parseInt(attrs['line'] ?? '', 10);
  if (!(line >= 1)) {
    return {};
  }
  const column = Number.parseInt(attrs['column'] ?? '', 10);
  return { location: { line, ...(column >= 1 ? { column } : {}) } };
}

function fileFindings(
  file: XmlElement,
  options: CheckstyleOptions,
  parseErrors: ParseErrors,
): JavaFinding[] {
  const filePath = normalizeReportPath(file.attrs['name'] ?? '', options.root);
  if (filePath === undefined) {
    return [];
  }
  const unique = identityCounter();
  return onceParseErrors(file, parseErrors).map((error): JavaFinding => {
    if (error.attrs['source'] === CHECKER) {
      return processingError(filePath, error.attrs['message'] ?? '', options);
    }
    const source = nonEmpty(error.attrs['source'], CHECKSTYLE);
    const detail = nonEmpty(error.attrs['message'], source);
    const parseError = JAVADOC_PARSE_ERROR.test(detail);
    const rule = parseError ? JAVADOC_PARSE : source;
    return {
      tool: options.tool ?? CHECKSTYLE,
      rule,
      path: filePath,
      identity: unique(hashIdentity(CHECKSTYLE, [rule, detail.replace(LINE_NUMBER, 'line')])),
      message: detail,
      classification: ENFORCEABLE_SEVERITIES.has(error.attrs['severity'] ?? ERROR)
        ? 'enforceable'
        : 'descriptive',
      ...errorLocation(error.attrs),
    };
  });
}

function onceParseErrors(file: XmlElement, seen: ParseErrors): XmlElement[] {
  return childrenNamed(file, ERROR).filter(({ attrs }) => {
    const message = attrs['message'] ?? '';
    if (!JAVADOC_PARSE_ERROR.test(message)) {
      return true;
    }
    const place = JSON.stringify([file.attrs['name'], attrs['line']]);
    const messages = seen.get(place) ?? new Set<string>();
    seen.set(place, messages);
    if (messages.has(message)) {
      return false;
    }
    messages.add(message);
    return true;
  });
}

function exceptionCause(message: string): string {
  const lines = message
    .split(TRACE_BREAK)
    .map((line) => line.trim())
    .filter((line) => line !== '' && !line.startsWith('at ') && !line.startsWith('...'));
  const causes = lines.flatMap((line) => {
    const detail = CAUSE.exec(line)?.groups?.['detail'];
    return detail === undefined ? [] : [detail];
  });
  const cause = causes[0] ?? lines[0] ?? 'no message';
  const points = Array.from(cause);
  return points.length > MAX_CAUSE_LENGTH
    ? `${points.slice(0, MAX_CAUSE_LENGTH).join('')}...`
    : cause;
}

function processingError(
  filePath: string,
  message: string,
  options: CheckstyleOptions,
): JavaFinding {
  const cause = exceptionCause(message);
  const position = POSITION.exec(cause)?.groups;
  return {
    tool: options.tool ?? CHECKSTYLE,
    rule: PROCESSING_ERROR,
    path: filePath,
    identity: hashIdentity(CHECKSTYLE, [PROCESSING_ERROR, filePath]),
    message: `Checkstyle could not process this file, so it has no Checkstyle findings: ${cause}`,
    classification: 'descriptive',
    ...(position === undefined
      ? {}
      : { location: { line: Number(position['line']), column: Number(position['column']) + 1 } }),
  };
}
