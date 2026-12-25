import { listNames } from '../../../messages/messages.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { Finding } from '../../../values/findings.mts';
import { textOf } from '../../../values/readers.mts';
import { required } from '../../../values/required.mts';
import { reuseFinding } from '../../reuse/reuse-finding.mts';
import { localValueAdvice } from '../local-values.mts';
import type {
  CopyGroup,
  NearHole,
  NearMatch,
  NearRun,
  NearSide,
  RunPlace,
} from '../near-types.mts';
import { holeList } from './hole-text.mts';

const PARTIAL_RUN = 'partial-run';
const SEVERAL_RUNS = 'partial-runs';

const FIXES: Readonly<Record<string, string>> = {
  same: 'Keep one, and call it from {places}.',
  values:
    'Extract one function that takes the differing values as parameters, and call it from {places}.',
  types:
    'Extract one function for {types}, generic or over a shared trait or supertype, and call it ' +
    'from {places}. Pass in what it cannot get from the type, such as a constructor.',
  'values,types':
    'Extract one function for {types}, generic or over a shared trait or supertype, that takes ' +
    'the differing values as parameters, and call it from {places}. Pass in what it cannot get ' +
    'from the type, such as a constructor.',
  [PARTIAL_RUN]: 'Extract lines {run} into one function, and call it from {places}.',
  [SEVERAL_RUNS]: 'Extract lines {run} into one function each, and call them from {places}.',
};

const SAME_DIFFERENCES: Readonly<Record<string, string>> = {
  names: 'apart from renamed names',
  logic: 'apart from how its logic is written (a solver proved both give the same results)',
  inlined: 'once same-file helper calls are inlined',
};

function differingParts(parameters: readonly NearHole[]): [string, number][] {
  const types = parameters.filter(({ passable }) => !passable).length;
  const parts: [string, number][] = [
    ['value', parameters.length - types],
    ['type', types],
  ];
  return parts.filter(([, count]) => count > 0);
}

function countedParts(parts: readonly [string, number][]): string {
  return parts
    .map(([noun, count]) => `${String(count)} ${noun}${count === 1 ? '' : 's'}`)
    .join(' and ');
}

function lines({ start, end }: NearRun): string {
  return start === end ? String(start) : `${String(start)}-${String(end)}`;
}

function runLines({ finding }: NearMatch, side: NearSide): string {
  return lines(present(present(finding.run)[side.side]));
}

function sameDifference(matches: readonly NearMatch[]): string {
  const proof = matches.map(({ finding }) => finding.proof).find((found) => found !== undefined);
  return textOf(SAME_DIFFERENCES[proof ?? 'names']);
}

function differenceOf({ matches, parameters }: CopyGroup): string {
  const match = present(matches[0]);
  if (match.finding.verdict === PARTIAL_RUN) {
    const [here, other] = match.pair;
    return `in lines ${runLines(match, here)} here and ${runLines(match, other)} there`;
  }
  if (parameters.length === 0) {
    return sameDifference(matches);
  }
  const example = matches.length === 1 ? '' : 'such as ';
  return `apart from ${countedParts(differingParts(parameters))} (${example}${holeList(parameters)})`;
}

function fixKey({ parameters, units, runs = [] }: CopyGroup): string {
  if (runs.length > 0) {
    return runs.length > units.length ? SEVERAL_RUNS : PARTIAL_RUN;
  }
  const parts = differingParts(parameters).map(([noun]) => `${noun}s`);
  return parts.length === 0 ? 'same' : parts.join(',');
}

function fixOf(group: CopyGroup, run: string): string {
  const { matches, units } = group;
  const key = fixKey(group);
  const isPair = units.length === 2;
  const advice = matches
    .map(({ finding, pair }) => localValueAdvice(finding.parameters, pair))
    .find((text) => text !== '');
  return (
    required(FIXES[key], `fix for ${key}`)
      .replace('{run}', () => run)
      .replace('{types}', isPair ? 'both types' : 'all the types')
      .replace('{places}', isPair ? 'both places' : `all ${String(units.length)} places`) +
    (advice ?? '')
  );
}

function placeOf({ name, file, start }: NearSide): string {
  return `${name} (${file}:${String(start)})`;
}

type Named = Readonly<Record<'name' | 'other' | 'difference' | 'fix', string>>;
type Report = { readonly here: NearSide; readonly values: Named };

function runsOf({ units }: CopyGroup, runs: readonly RunPlace[], place: number): string {
  const own = runs.filter((_, index) => index % units.length === place);
  return listNames(own.map(({ run }) => lines(run)));
}

function runReport(group: CopyGroup, runs: readonly RunPlace[]): Report {
  const last = group.units.length - 1;
  const { unit: here } = present(runs[last]);
  const others = runs
    .slice(0, last)
    .map(({ unit }, place) => `${unit.name} (${unit.file}:${runsOf(group, runs, place)})`);
  const run = runsOf(group, runs, last);
  return {
    here,
    values: {
      name: here.name,
      other: listNames(others),
      difference: `in lines ${run} here`,
      fix: fixOf(group, run),
    },
  };
}

function copyReport(group: CopyGroup): Report {
  const match = present(group.matches.at(-1));
  const [here, first] = match.pair;
  const others = group.matches.slice(0, -1).map(({ pair }) => pair[0]);
  return {
    here,
    values: {
      name: here.name,
      other: listNames([first, ...others].map(placeOf)),
      difference: differenceOf(group),
      fix: fixOf(group, match.finding.verdict === PARTIAL_RUN ? runLines(match, here) : ''),
    },
  };
}

export function groupFinding(group: CopyGroup, analyzerName: string): Finding {
  const { units, runs = [] } = group;
  const { here, values } = runs.length > 2 ? runReport(group, runs) : copyReport(group);
  return reuseFinding(analyzerName, {
    key: 'nearDuplicate',
    path: here.file,
    identity: `near-duplicate${runs.length === 0 ? '' : '-run'}:${units.join('|')}`,
    symbol: here.name,
    line: here.start,
    values,
  });
}
