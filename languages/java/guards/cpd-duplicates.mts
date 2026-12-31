import type { JavaFinding } from '../adapters/typed/java-values.mts';
import type { GuardModule } from '../builds/paths/module-path.mts';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { firstPerPair, pairIndex } from '../../../shared/clone-pairs/pair-index.mts';
import { evaluateDuplicates } from '../../../shared/rules/duplicates.mts';
import { projectFile } from '../../../shared/ingest/report-records.mts';
import {
  byFile,
  readCpdXml,
  type CpdDuplication,
  type CpdRange as Side,
  type CpdXml,
} from './cpd/xml/cpd-xml.mts';
import type { DuplicateClone } from '../../../core/tooling/jscpd/duplicate-scan.mts';
import { fieldOf, numberOr, textOf } from '../../../shared/values/readers.mts';
import { javaCloneNoise } from './clones/java-clones.mts';
import { isAccessorOnly, isDataTable } from './cpd/boilerplate.mts';
import { LITERAL_OR_COMMENT } from '../ingest/source-text.mts';
import {
  CPD_IDENTITY_PREFIX,
  cpdNotRun,
  readCpdReport,
  skippedPaths,
  type CpdFinding,
} from './cpd/cpd-report.mts';
import { memoized, once } from '../../../shared/values/caching/memoized.mts';
import { liesUnderRoot } from '../builds/paths/module-path.mts';

type Clone = {
  readonly first: Side;
  readonly second: Side;
  readonly fragment: string;
  readonly shape: string;
  readonly lines: number;
  readonly tokens: number;
};
type Range = Pick<Side, 'file' | 'line' | 'endLine'>;
type CoveredRanges = { readonly first: Side; readonly second: Side };
type Reportable = CpdFinding & Pick<JavaFinding, 'location'>;
type FindingsOptions = {
  readonly projectRoot: string;
  readonly sourceRoots?: readonly string[];
  readonly testRoots: readonly string[];
  readonly module?: GuardModule | undefined;
  readonly isGenerated?: ((file: string) => boolean) | undefined;
  readonly parse?: CpdParser | undefined;
};
export type CpdParser = (read: {
  readonly reportRoot: string;
  readonly projectRoot: string;
  readonly xml: string;
}) => CpdXml;

const DUPLICATES_TOOL = 'duplicates';
const TEST_ADVICE =
  'Extract a helper, or fold the cases into one @ParameterizedTest. Keep one copy and call it from both places.';
const NUMBER = /(?:\b\d|\.\d)(?:[eEpP][+-]|[\w.])*/g;
const WORD = /[\w$]+/g;

type FileNamer = (reported: string) => string;

function fileNamer(projectRoot: string): FileNamer {
  return memoized((reported: string) => {
    const relative = path.isAbsolute(reported) ? path.relative(projectRoot, reported) : reported;
    return relative.split(path.sep).join('/').replaceAll('\\', '/');
  });
}

type LineReader = (file: string) => readonly string[];

function lineReader(projectRoot: string): LineReader {
  return memoized((file: string) => {
    const absolute = projectFile(projectRoot, file);
    return absolute !== undefined && existsSync(absolute)
      ? readFileSync(absolute, 'utf8').split(/\r?\n/)
      : [];
  });
}

function linesOf(readLines: LineReader, side: Side): string[] {
  return readLines(side.file).slice(side.line - 1, side.endLine);
}

function clonedText(lines: readonly string[], side: Side): string {
  const cut = [...lines];
  if (cut.length > 0 && side.endColumn !== undefined) {
    cut[cut.length - 1] = textOf(cut[cut.length - 1]).slice(0, side.endColumn - 1);
  }
  if (cut.length > 0 && side.column !== undefined) {
    cut[0] = textOf(cut[0]).slice(side.column - 1);
  }
  return cut.join('\n');
}

export function tokenShape(text: string): string {
  return text
    .replace(LITERAL_OR_COMMENT, ' ')
    .replace(NUMBER, ' ')
    .replace(WORD, ' ')
    .replace(/\s+/g, '');
}

function duplicatedText(first: Side, { lines, tokens }: CpdDuplication, readLines: LineReader) {
  const text = linesOf(readLines, first);
  return { fragment: text.join('\n'), shape: tokenShape(clonedText(text, first)), lines, tokens };
}

function pairsOf([first, ...others]: readonly Side[]): CoveredRanges[] {
  return first === undefined ? [] : others.map((second) => ({ first, second }));
}

export function cpdClones(
  report: CpdXml,
  projectRoot: string,
  isKept: (pair: CoveredRanges) => boolean = () => true,
): Clone[] {
  const readLines = lineReader(projectRoot);
  return report.duplications.flatMap((duplication) => {
    const pairs = pairsOf(duplication.ranges).filter(isKept);
    const [pair] = pairs;
    if (pair === undefined) {
      return [];
    }
    const shared = duplicatedText(pair.first, duplication, readLines);
    return pairs.map((sides) => ({ ...sides, ...shared }));
  });
}

function byPairAndShape(left: Clone, right: Clone): number {
  return (
    [
      byFile(left.first, right.first),
      byFile(left.second, right.second),
      left.shape.localeCompare(right.shape),
    ].find((order) => order !== 0) ?? 0
  );
}

function overlaps(left: Range, right: Range): boolean {
  return left.file === right.file && left.line <= right.endLine && right.line <= left.endLine;
}

function sameClone(
  clone: Pick<Clone, 'first' | 'second'>,
  other: Pick<Clone, 'first' | 'second'>,
): boolean {
  return (
    (overlaps(clone.first, other.first) && overlaps(clone.second, other.second)) ||
    (overlaps(clone.first, other.second) && overlaps(clone.second, other.first))
  );
}

function isBoilerplate(fragment: string): boolean {
  return fragment !== '' && (isAccessorOnly(fragment) || isDataTable(fragment));
}

export function distinctPairs(): (pair: CoveredRanges) => boolean {
  const isFirst = firstPerPair(sameClone);
  return (pair) => !overlaps(pair.first, pair.second) && isFirst(pair);
}

function jscpdRange(side: unknown, lines: unknown): Range {
  const line = numberOr(fieldOf(side, 'line'), 0);
  return { file: textOf(fieldOf(side, 'file')), line, endLine: line + numberOr(lines, 1) - 1 };
}

function cloneList(
  report: CpdXml,
  projectRoot: string,
  isGenerated: (file: string) => boolean,
): Clone[] {
  const isNoise = javaCloneNoise(projectRoot);
  const isBoilerplateText = memoized(isBoilerplate);
  const isDistinct = distinctPairs();
  function isKept(pair: CoveredRanges): boolean {
    return !isGenerated(pair.first.file) && isDistinct(pair);
  }
  return cpdClones(report, projectRoot, isKept).filter(
    (clone) => !(isBoilerplateText(clone.fragment) || isNoise(clone)),
  );
}

export function cpdParser(): CpdParser {
  const reports = new Map<string, CpdXml>();
  return ({ reportRoot, projectRoot, xml }) => {
    const key = [projectRoot, reportRoot, String(xml.length)].join('\0');
    const report = reports.get(key) ?? readCpdXml(xml, fileNamer(projectRoot));
    reports.set(key, report);
    return report;
  };
}

function readCpdRanges(reportRoot: string, projectRoot: string, parse: CpdParser): CoveredRanges[] {
  const read = readCpdReport(reportRoot);
  return read.kind === 'report'
    ? parse({ reportRoot, projectRoot, xml: read.xml }).duplications.flatMap(({ ranges }) =>
        pairsOf(ranges),
      )
    : [];
}

export function coveredByCpd(
  modules: readonly { readonly reportRoot: string }[],
  projectRoot: string,
  parse: CpdParser = cpdParser(),
): (clone: DuplicateClone) => boolean {
  const indexed = once(() =>
    pairIndex(modules.flatMap((module) => readCpdRanges(module.reportRoot, projectRoot, parse))),
  );
  return (clone) => {
    const range = {
      first: jscpdRange(clone['first'], clone['lines']),
      second: jscpdRange(clone['second'], clone['lines']),
    };
    return indexed()(range).some((other) => sameClone(range, other));
  };
}

function testAdvised(finding: Reportable, testFiles: (file: string) => boolean): string {
  const clone = /^This code repeats (\S+?)(?::\d+)?(?: \(\d+ lines\))?\./.exec(finding.message);
  const inTests = testFiles(finding.path) && clone !== null && testFiles(textOf(clone[1]));
  return inTests
    ? finding.message.replace(/ Keep one copy.*$/, ` ${TEST_ADVICE}`)
    : finding.message;
}

function asCpdFinding(finding: Reportable, testFiles: (file: string) => boolean): Reportable {
  return {
    ...finding,
    message: testAdvised(finding, testFiles),
    identity: `${CPD_IDENTITY_PREFIX}${finding.identity}`,
  };
}

export function readCpdFindings(reportRoot: string, options: FindingsOptions): Reportable[] {
  const { projectRoot, sourceRoots, testRoots, module, isGenerated = () => false } = options;
  const read = readCpdReport(reportRoot);
  if (read.kind === 'missing') {
    return [];
  }
  if (read.kind === 'failed') {
    return [cpdNotRun(read.reason, [...(sourceRoots ?? []), ...testRoots], module)];
  }
  const report = (options.parse ?? cpdParser())({ reportRoot, projectRoot, xml: read.xml });
  const clones = cloneList(report, projectRoot, isGenerated);
  function inTests(file: string): boolean {
    return testRoots.some((root) => liesUnderRoot(root, file));
  }
  const shaped = clones
    .map((clone) => ({ ...clone, fragment: clone.shape }))
    .sort((left, right) => byPairAndShape(left, right));
  const findings = evaluateDuplicates(shaped, DUPLICATES_TOOL)
    .filter((finding) => finding.classification === 'enforceable')
    .map((finding) => asCpdFinding(finding, inTests));
  return [...skippedPaths(reportRoot, { projectRoot, errors: report.errors }), ...findings];
}
