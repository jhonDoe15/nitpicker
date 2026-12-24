import { readReportWithEngine } from '../../builds/checkstyle/checkstyle-xml.mts';
import { reviewJavadoc } from './javadoc/checkstyle-javadoc.mts';
import { reviewStraySemicolon } from './checkstyle/stray-semicolon.mts';
import { ingestCheckstyle } from '../../ingest/formatting/checkstyle.mts';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { ingestFormatCheck as untypedIngestFormatCheck } from '../../../../shared/ingest/format-check.mts';
import { projectRelative as untypedProjectRelative } from '../../../../shared/ingest/sarif.mts';
import { containedPath as untypedContainedPath } from '../../../../shared/paths/contained-path.mts';
import { formatAdvice } from '../../../../shared/messages/format/format-advice.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { JAVA_FORMATTER_TOOLS, NOT_YOUR_JAVA_FORMATTER } from '../style/java-style.mts';

const containedPath: (
  root: string,
  relative: string,
  options: { readonly outside: (relative: string) => string },
) => string = untypedContainedPath;

type FormatFinding = { readonly path: string; readonly [field: string]: unknown };
type FormatRequest = {
  readonly reportRoot: string;
  readonly roots: readonly string[];
  readonly javaStyle: string;
};
type CheckstyleRequest = {
  readonly reportRoot: string;
  readonly roots: readonly string[];
  readonly projectRoot: string;
  readonly mainCheckstyle: string | undefined;
};

const ingestFormatCheck: (
  text: string,
  options: { readonly tool: string; readonly message: string },
) => { readonly findings: readonly FormatFinding[] } = untypedIngestFormatCheck;
const projectRelative: (uri: string, roots: readonly string[]) => string | undefined =
  untypedProjectRelative;

export const FORMAT_ERRORS = 'format-errors.txt';
export { FORMAT_FILES, withoutRefutedFormat } from './skips/refuted-formatter.mts';
const FORMATTER_ERROR = /^(?<file>.+):(?<line>\d+):(?<column>\d+): error: (?<message>.*)$/u;
const JVM_NOTE = /^(?:NOTE: )?Picked up /u;
const CARET = /^\s*\^\s*$/u;
const PROCESSING_ERROR = 'processing-error';

function excerptLength(lines: readonly string[], at: number): number {
  if (CARET.test(lines[at + 1] ?? '')) {
    return 1;
  }
  return CARET.test(lines[at + 2] ?? '') ? 2 : 0;
}

export function unreadFormatLines(
  stderr: string,
  files: readonly string[],
): readonly string[] | undefined {
  const passed = new Set(files);
  const lines = stderr.split(/\r?\n/u).filter((line) => line.trim() !== '' && !JVM_NOTE.test(line));
  const unread: string[] = [];
  let excerpt = 0;
  for (const [at, line] of lines.entries()) {
    if (excerpt > 0) {
      excerpt -= 1;
      continue;
    }
    if (!passed.has(FORMATTER_ERROR.exec(line)?.groups?.['file'] ?? '')) {
      return undefined;
    }
    unread.push(line);
    excerpt = excerptLength(lines, at);
  }
  return unread.length > 0 ? unread : undefined;
}

function unreadFindings(
  reportRoot: string,
  roots: readonly string[],
  tool: string,
): FormatFinding[] {
  const file = path.join(reportRoot, FORMAT_ERRORS);
  const lines = existsSync(file) ? readFileSync(file, 'utf8').split(/\r?\n/u) : [];
  return lines.flatMap((line) => {
    const found = FORMATTER_ERROR.exec(line)?.groups;
    if (found === undefined) {
      return [];
    }
    const file = textOf(found['file']);
    const relative = projectRelative(file, roots) ?? file;
    return [
      {
        tool,
        rule: PROCESSING_ERROR,
        path: relative,
        identity: `${PROCESSING_ERROR}:${relative}`,
        message: `${tool} could not read this file, so its format was not checked: ${textOf(found['message'])}`,
        classification: 'descriptive',
        location: { line: Number(found['line']), column: Number(found['column']) },
      },
    ];
  });
}

export function formatFindings({
  reportRoot,
  roots,
  javaStyle,
}: FormatRequest): readonly FormatFinding[] {
  const formatLines = readFileSync(path.join(reportRoot, 'format.txt'), 'utf8')
    .split(/\r?\n/)
    .map((line) => projectRelative(line.trim(), roots) ?? line);
  const { tool } = JAVA_FORMATTER_TOOLS[javaStyle] ?? JAVA_FORMATTER_TOOLS.google;
  return [
    ...ingestFormatCheck(formatLines.join('\n'), {
      tool,
      message: javaFormatMessage(javaStyle),
    }).findings,
    ...unreadFindings(reportRoot, roots, tool),
  ];
}

export function javaFormatMessage(javaStyle: string): string {
  const { label } = JAVA_FORMATTER_TOOLS[javaStyle] ?? JAVA_FORMATTER_TOOLS.google;
  return `File is not formatted with ${label}. ${formatAdvice()} ${NOT_YOUR_JAVA_FORMATTER}`;
}

const CHECKSTYLE_SOURCE_SET_REPORT = /^checkstyle-.+\.xml$/u;

export function checkstyleFindings({
  reportRoot,
  roots,
  projectRoot,
  mainCheckstyle,
}: CheckstyleRequest): FormatFinding[] {
  const sourceSetReports = readdirSync(reportRoot)
    .filter((name) => CHECKSTYLE_SOURCE_SET_REPORT.test(name))
    .sort()
    .map((name) => readReportWithEngine(reportRoot, name));
  function read(file: string): string {
    return readFileSync(containedFilePath(projectRoot, file), 'utf8');
  }
  const javadoc = reviewJavadoc(read);
  const semicolon = reviewStraySemicolon(read);
  return [mainCheckstyle, ...sourceSetReports]
    .filter((checkstyle): checkstyle is string => Boolean(checkstyle))
    .flatMap((checkstyle) =>
      roots.flatMap((root) =>
        ingestCheckstyle(checkstyle, { root })
          .findings.filter((finding) => existsSync(containedFilePath(projectRoot, finding.path)))
          .flatMap(javadoc)
          .flatMap(semicolon),
      ),
    );
}

function containedFilePath(reportRoot: string, name: string): string {
  return containedPath(reportRoot, name, {
    outside: (relative) => `Report path escapes its directory: ${relative}`,
  });
}
