import { withoutAnsi } from '../../../../../shared/messages/terminal/terminal-text.mts';
import type { ReportEntry } from '../../../../../shared/values/findings.mts';
import { inPriorityOrder } from '../rule-groups/finding-order.mts';
import { advised, hasRoute } from './advice.mts';
import { isSurvivor } from './mutant-row.mts';
import { type PlaceLine, type RowOptions, codeCount, renderedPlace } from './place-rows.mts';
import { type Place, type PlacedFile, placedFiles, placeTitle } from './places.mts';
import { restLines } from './rest/rest-lines.mts';

export type PlaceOptions = {
  readonly budget: number;
  readonly label: (text: string) => string;
  readonly heading: (text: string) => string;
  readonly showCommand: string;
};

type Shown = {
  readonly place: Place;
  readonly lines: readonly PlaceLine[];
  readonly hidden: number;
};

const EXCEPTION_HINT =
  '  If a finding is right as it is, the full diagnostics hold the exception to add, after "If this is intended".';
const FEW_MUTANTS = 3;
const LONGEST_ROW = 1200;
const REST_SHARE = 0.2;
const MISSES_BEFORE_STOP = 5;

export function lengthOf(lines: readonly string[]): number {
  return lines.reduce((total, line) => total + withoutAnsi(line).length + 1, 0);
}

function countOf(lines: readonly PlaceLine[]): number {
  return lines.reduce((total, { findings }) => total + findings, 0);
}

function placeBlock(place: Place, lines: readonly PlaceLine[]): PlaceLine[] {
  const title = placeTitle(place);
  const indent = title === undefined ? '    ' : '      ';
  return [
    ...(title === undefined ? [] : [{ text: `    ${title}`, findings: 0 }]),
    ...lines.map(({ text, findings }) => ({ text: `${indent}${text}`, findings })),
  ];
}

function blocksOf(
  files: readonly PlacedFile[],
  wanted: ReadonlySet<Place>,
  options: RowOptions,
): Shown[] {
  let { told } = options;
  return files
    .flatMap(({ places }) => places.filter((place) => wanted.has(place)))
    .map((place) => {
      const rendered = renderedPlace(place, { ...options, told });
      ({ told } = rendered);
      return { place, lines: placeBlock(place, rendered.lines), hidden: 0 };
    });
}

function cutTo(budget: number, { place, lines }: Shown): Shown {
  let left = budget - place.path.length;
  const tooFar = lines.findIndex(({ text }) => {
    left -= lengthOf([text]);
    return left < 0;
  });
  const kept = tooFar === -1 ? lines : lines.slice(0, tooFar);
  const last = kept.findLastIndex(({ findings }) => findings > 0);
  return tooFar === -1
    ? { place, lines, hidden: 0 }
    : { place, lines: kept.slice(0, last + 1), hidden: countOf(lines) - countOf(kept) };
}

function fitting(files: readonly PlacedFile[], budget: number, options: RowOptions): Shown[] {
  const [first, ...others] = files
    .flatMap(({ places }) => places)
    .toSorted((left, right) => codeCount(right) - codeCount(left));
  if (first === undefined) {
    return [];
  }
  const wanted = new Set([first]);
  let shown = blocksOf(files, wanted, options).map((block) => cutTo(budget, block));
  let misses = shown.some(({ hidden }) => hidden > 0) ? MISSES_BEFORE_STOP : 0;
  for (const place of others) {
    if (misses >= MISSES_BEFORE_STOP) {
      break;
    }
    const wider = blocksOf(files, new Set([...wanted, place]), options);
    if (lengthOf(fileLines(files, wider, (path) => path)) <= budget) {
      wanted.add(place);
      shown = wider;
    } else {
      misses += 1;
    }
  }
  return shown;
}

function hiddenLine(hidden: number): string[] {
  const noun = hidden === 1 ? 'finding' : 'findings';
  return hidden === 0 ? [] : [`      … ${String(hidden)} more ${noun} here`];
}

function fileLines(
  files: readonly PlacedFile[],
  shown: readonly Shown[],
  heading: PlaceOptions['heading'],
): string[] {
  const byPlace = new Map(shown.map((entry) => [entry.place, entry]));
  return files.flatMap(({ path, places }) => {
    const blocks = places.flatMap((place) => {
      const { lines = [], hidden = 0 } = byPlace.get(place) ?? {};
      return [...lines.map(({ text }) => text), ...hiddenLine(hidden)];
    });
    return blocks.length === 0 ? [] : [`  ${heading(path)}`, ...blocks];
  });
}

export function placeLines(findings: readonly ReportEntry[], options: PlaceOptions): string[] {
  const { budget, heading, showCommand, label } = options;
  const entries = advised(inPriorityOrder(findings));
  const files = placedFiles(entries);
  const rows: RowOptions = {
    told: new Set(),
    mutantsInFull: entries.filter(isSurvivor).length <= FEW_MUTANTS,
    longest: Infinity,
    label,
  };
  const everything = blocksOf(files, new Set(files.flatMap(({ places }) => places)), rows);
  const isShort = lengthOf(fileLines(files, everything, (path) => path)) <= budget;
  const shown = isShort
    ? everything
    : fitting(files, budget * (1 - REST_SHARE), { ...rows, longest: LONGEST_ROW });
  const lines = fileLines(files, shown, heading);
  const hidden = new Map(shown.map((entry) => [entry.place, entry.hidden]));
  return [
    ...lines,
    ...restLines(files, hidden, { showCommand, room: budget - lengthOf(lines) }),
    ...(findings.some(hasRoute) ? [EXCEPTION_HINT] : []),
  ];
}
