import type { GuardModule } from '../builds/paths/module-path.mts';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { keepFirstPerPair, pairIndex } from '../../../shared/clone-pairs/pair-index.mts';
import { evaluateDuplicates } from '../../../shared/rules/duplicates.mts';
import {
  projectFile,
  childrenNamed,
  parseXml,
  type XmlElement,
} from '../../../shared/ingest/report-records.mts';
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
import { memoized } from '../../../shared/values/caching/memoized.mts';
import { liesUnderRoot } from '../builds/paths/module-path.mts';

type Side = {
  readonly file: string;
  readonly line: number;
  readonly endLine: number;
  readonly column?: number;
  readonly endColumn?: number;
};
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
type Reportable = CpdFinding & { readonly location?: unknown };
type FindingsOptions = {
  readonly projectRoot: string;
  readonly sourceRoots?: readonly string[];
  readonly testRoots: readonly string[];
  readonly module?: GuardModule | undefined;
};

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

function fileRange(element: XmlElement, nameOf: FileNamer): Side {
  return {
    file: nameOf(textOf(element.attrs['path'])),
    line: Number(element.attrs['line']),
    endLine: Number(element.attrs['endline']),
    ...(element.attrs['column'] === undefined ? {} : { column: Number(element.attrs['column']) }),
    ...(element.attrs['endcolumn'] === undefined
      ? {}
      : { endColumn: Number(element.attrs['endcolumn']) }),
  };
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

function byFile(left: Pick<Side, 'file'>, right: Pick<Side, 'file'>): number {
  return left.file.localeCompare(right.file);
}

function rangesOf(duplication: XmlElement, nameOf: FileNamer): Side[] {
  return childrenNamed(duplication, 'file')
    .map((element) => fileRange(element, nameOf))
    .sort(byFile);
}

function pairsOf([first, ...others]: readonly Side[]): CoveredRanges[] {
  return first === undefined ? [] : others.map((second) => ({ first, second }));
}

function clonesOf(duplication: XmlElement, nameOf: FileNamer, readLines: LineReader): Clone[] {
  const pairs = pairsOf(rangesOf(duplication, nameOf));
  const [pair] = pairs;
  if (pair === undefined) {
    return [];
  }
  const { first } = pair;
  const text = linesOf(readLines, first);
  const shared = {
    fragment: text.join('\n'),
    shape: tokenShape(clonedText(text, first)),
    lines: Number(duplication.attrs['lines']),
    tokens: Number(duplication.attrs['tokens']),
  };
  return pairs.map((sides) => ({ ...sides, ...shared }));
}

export function cpdClones(report: XmlElement, projectRoot: string): Clone[] {
  const nameOf = fileNamer(projectRoot);
  const readLines = lineReader(projectRoot);
  return childrenNamed(report, 'duplication').flatMap((duplication) =>
    clonesOf(duplication, nameOf, readLines),
  );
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

export function distinctClones<Item extends Pick<Clone, 'first' | 'second'>>(
  clones: readonly Item[],
): Item[] {
  return keepFirstPerPair(
    clones.filter((clone) => !overlaps(clone.first, clone.second)),
    sameClone,
  );
}

function jscpdRange(side: unknown, lines: unknown): Range {
  const line = numberOr(fieldOf(side, 'line'), 0);
  return { file: textOf(fieldOf(side, 'file')), line, endLine: line + numberOr(lines, 1) - 1 };
}

function cloneList(report: XmlElement, projectRoot: string): Clone[] {
  const isNoise = javaCloneNoise(projectRoot);
  const isBoilerplateText = memoized(isBoilerplate);
  return distinctClones(cpdClones(report, projectRoot)).filter(
    (clone) => !(isBoilerplateText(clone.fragment) || isNoise(clone)),
  );
}

function readCpdRanges(reportRoot: string, projectRoot: string): CoveredRanges[] {
  const read = readCpdReport(reportRoot);
  const nameOf = fileNamer(projectRoot);
  return read.kind === 'report'
    ? childrenNamed(parseXml(read.xml), 'duplication').flatMap((duplication) =>
        pairsOf(rangesOf(duplication, nameOf)),
      )
    : [];
}

export function coveredByCpd(
  modules: readonly { readonly reportRoot: string }[],
  projectRoot: string,
): (clone: DuplicateClone) => boolean {
  const cpdRangesOf = pairIndex(
    modules.flatMap((module) => readCpdRanges(module.reportRoot, projectRoot)),
  );
  return (clone) => {
    const range = {
      first: jscpdRange(clone['first'], clone['lines']),
      second: jscpdRange(clone['second'], clone['lines']),
    };
    return cpdRangesOf(range).some((other) => sameClone(range, other));
  };
}

function withTestAdvice(finding: Reportable, testFiles: (file: string) => boolean): Reportable {
  const clone = /^This code repeats (\S+?)(?::\d+)?(?: \(\d+ lines\))?\./.exec(finding.message);
  const inTests = testFiles(finding.path) && clone !== null && testFiles(textOf(clone[1]));
  return inTests
    ? { ...finding, message: finding.message.replace(/ Keep one copy.*$/, ` ${TEST_ADVICE}`) }
    : finding;
}

export function readCpdFindings(
  reportRoot: string,
  { projectRoot, sourceRoots, testRoots, module }: FindingsOptions,
): Reportable[] {
  const read = readCpdReport(reportRoot);
  if (read.kind === 'missing') {
    return [];
  }
  if (read.kind === 'failed') {
    return [cpdNotRun(read.reason, [...(sourceRoots ?? []), ...testRoots], module)];
  }
  const report = parseXml(read.xml);
  const clones = cloneList(report, projectRoot);
  function inTests(file: string): boolean {
    return testRoots.some((root) => liesUnderRoot(root, file));
  }
  const shaped = clones
    .map((clone) => ({ ...clone, fragment: clone.shape }))
    .sort((left, right) => byPairAndShape(left, right));
  const findings = evaluateDuplicates(shaped, DUPLICATES_TOOL)
    .filter((finding) => finding.classification === 'enforceable')
    .map((finding) => withTestAdvice(finding, inTests))
    .map((finding) => ({
      ...finding,
      identity: `${CPD_IDENTITY_PREFIX}${finding.identity}`,
    }));
  return [...skippedPaths(reportRoot, { projectRoot, report }), ...findings];
}
