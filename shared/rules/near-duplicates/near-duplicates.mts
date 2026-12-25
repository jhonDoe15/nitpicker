import { findNearDuplicates } from '../../near-duplicates/engine.mts';
import type { ProveLogic, SkippedPair } from '../../near-duplicates/engine.mts';
import { equalUnitsCheck } from '../../near-duplicates/equal-units.mts';
import { compareText } from '../../near-duplicates/tree/keys.mts';
import { RULE_IDS } from '../../policy.mts';
import { listNames } from '../../messages/messages.mts';
import { reuseFinding } from '../reuse/reuse-finding.mts';
import { crashFindings, type RuleCrash } from '../crashes/rule-crashes.mts';
import { isLeftToCloneAnalyzer } from './clones/clone-analyzer.mts';
import { oncePerCopy, type CopyCheck } from './groups/copy-groups.mts';
import { isObjectContractBoilerplate } from './object-contract.mts';
import { localValueAdvice } from './local-values.mts';
import { isPlatformVariant } from './platform-variants.mts';
import { isSeparateRustPair } from './rust/separate-items.mts';
import { isTypeSpecialized } from './type-families.mts';
import { shortText } from '../../near-duplicates/unit-parts.mts';
import { present } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { textOf } from '../../values/readers.mts';
import { required } from '../../values/required.mts';
import type { Finding } from '../../values/findings.mts';
import type { FactUnit, RuleContext } from '../facts/typed/fact-types.mts';
import type {
  NearFinding,
  NearHole,
  NearMatch,
  NearPair,
  NearRun,
  NearSide,
} from './near-types.mts';

const PARAMETERIZABLE = 'parameterizable';
const SHOWN_TEXT = 40;
const SHOWN_BEFORE = 12;
const TYPE_HOME = /^(?<pointers>\**)[\w./~-]+#(?=\w+$)/u;

const FIXES: Readonly<Record<string, string>> = {
  same: 'Keep one, and call it from both places.',
  values:
    'Extract one function that takes the differing values as parameters, and call it from both places.',
  types:
    'Extract one function for both types, generic or over a shared trait or supertype, and call it ' +
    'from both places. Pass in what it cannot get from the type, such as a constructor.',
  'values,types':
    'Extract one function for both types, generic or over a shared trait or supertype, that takes ' +
    'the differing values as parameters, and call it from both places. Pass in what it cannot get ' +
    'from the type, such as a constructor.',
  'partial-run': 'Extract lines {run} into one function, and call it from both places.',
};

const SAME_DIFFERENCES: Readonly<Record<string, string>> = {
  names: 'apart from renamed names',
  logic: 'apart from how its logic is written (a solver proved both give the same results)',
  inlined: 'once same-file helper calls are inlined',
};

function unitIdOf({ file, name }: { readonly file: string; readonly name: string }): string {
  return `${file}#${name}`;
}

function valueText({ value }: TreeNode): string {
  return value ?? '';
}

function withoutSharedPrefix(value: string, other: string): string {
  const own = value.replace(/^[a-z]+:/u, '');
  const theirs = other.replace(/^[a-z]+:/u, '');
  const shared = Array.from(own).findIndex((character, index) => character !== theirs[index]);
  const cut = own.slice(0, shared === -1 ? own.length : shared).search(/[^./]*$/u);
  return own.slice(cut);
}

function placeOf({ kind, start }: TreeNode): string {
  return start === undefined ? `the ${kind}` : `the ${kind} on line ${String(start)}`;
}

function nodeText(node: TreeNode, other: TreeNode): string {
  if (node.kind === 'name' && node.text === other.text) {
    return withoutSharedPrefix(valueText(node), valueText(other));
  }
  return node.text === undefined ? placeOf(node) : shortText(node.text, SHOWN_TEXT);
}

function holeText(node: TreeNode, other: TreeNode): string {
  if (node.kind === 'none') {
    return 'nothing';
  }
  if (node.kind === 'literal') {
    return shortText(valueText(node), SHOWN_TEXT);
  }
  if (node.kind === 'type') {
    return shortText(valueText(node).replace(TYPE_HOME, '$<pointers>'), SHOWN_TEXT);
  }
  return nodeText(node, other);
}

function textFromDifference(node: TreeNode, other: TreeNode): string {
  const own = Array.from(valueText(node));
  const theirs = Array.from(valueText(other));
  const first = own.findIndex((character, index) => character !== theirs[index]);
  const start = Math.max(0, (first === -1 ? own.length : first) - SHOWN_BEFORE);
  return `...${shortText(own.slice(start).join(''), SHOWN_TEXT)}`;
}

function holeTexts(here: TreeNode, there: TreeNode): string {
  const texts = [holeText(here, there), holeText(there, here)];
  const [own, other] = texts;
  if (own !== other) {
    return texts.join(' / ');
  }
  const cut = [textFromDifference(here, there), textFromDifference(there, here)];
  return (cut[0] === cut[1] ? [placeOf(here), placeOf(there)] : cut).join(' / ');
}

function holeList(parameters: readonly NearHole[], side: number): string {
  return listNames(
    parameters.map((parameter) => {
      const [here, there]: [TreeNode, TreeNode] =
        side === 0 ? [parameter.a, parameter.b] : [parameter.b, parameter.a];
      return holeTexts(here, there);
    }),
  );
}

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

function fixOf({ verdict, parameters = [] }: NearFinding): string {
  const key =
    verdict === PARAMETERIZABLE
      ? differingParts(parameters)
          .map(([noun]) => `${noun}s`)
          .join(',')
      : verdict;
  return required(FIXES[key], `fix for ${key}`);
}

function lines({ start, end }: NearRun): string {
  return start === end ? String(start) : `${String(start)}-${String(end)}`;
}

function differenceOf(finding: NearFinding, [here, other]: NearPair): string {
  if (finding.verdict === 'same') {
    return textOf(SAME_DIFFERENCES[finding.proof ?? 'names']);
  }
  if (finding.verdict === PARAMETERIZABLE) {
    const parameters = present(finding.parameters);
    return `apart from ${countedParts(differingParts(parameters))} (${holeList(parameters, here.side)})`;
  }
  const run = present(finding.run);
  return `in lines ${lines(present(run[here.side]))} here and ${lines(present(run[other.side]))} there`;
}

function sides(finding: NearFinding, units: ReadonlyMap<string, FactUnit>): NearPair {
  const located = finding.units.map((id, side): NearSide => ({ ...present(units.get(id)), side }));
  const [first, second] = located.toSorted((left, right) =>
    compareText(unitIdOf(right), unitIdOf(left)),
  );
  return [present(first), present(second)];
}

function nearDuplicateFinding(
  finding: NearFinding,
  { pair, analyzerName }: { readonly pair: NearPair; readonly analyzerName: string },
): Finding {
  const [here, other] = pair;
  const run = finding.run === undefined ? undefined : lines(present(finding.run[here.side]));
  return reuseFinding(analyzerName, {
    key: 'nearDuplicate',
    path: here.file,
    identity: `near-duplicate:${pair.map(unitIdOf).toSorted(compareText).join('|')}`,
    symbol: here.name,
    line: here.start,
    values: {
      name: here.name,
      other: `${other.name} (${other.file}:${String(other.start)})`,
      difference: differenceOf(finding, pair),
      fix:
        fixOf(finding).replace('{run}', () => String(run)) +
        localValueAdvice(present(finding.parameters), pair),
    },
  });
}

function warnOfSkipped(failed: readonly SkippedPair[]): void {
  const [first] = failed;
  if (first !== undefined) {
    process.emitWarning(
      `The near-duplicate check skipped ${String(failed.length)} pair(s) it could not compare. ` +
        `The first is ${first.units.join(' and ')}: ${first.reason}`,
    );
  }
}

function fileOfUnit(id: string): string {
  return id.slice(0, id.indexOf('#'));
}

function isExceptedPair({ units }: SkippedPair, isExcepted: RuleContext['isExcepted']): boolean {
  return units.some((id) => isExcepted(RULE_IDS.nearDuplicate, fileOfUnit(id)));
}

function skippedCrash({ units, reason }: SkippedPair): RuleCrash {
  const [first = ''] = units;
  return {
    rule: RULE_IDS.nearDuplicate,
    file: fileOfUnit(first),
    subject: units.map((unit) => `\`${unit}\``).join(' with '),
    error: reason,
  };
}

export type NearDuplicateSearch = {
  readonly search?: typeof findNearDuplicates;
  readonly proveLogic?: ProveLogic | undefined;
  readonly withoutEngine?: 'notice' | 'javascript';
  readonly exactCopies?: 'reported' | 'left-to-duplicate-clone';
  readonly onSkipped?: (skipped: SkippedPair) => void;
};

type MatchOptions = Pick<RuleContext, 'isExcepted'> & NearDuplicateSearch;

function isReported(match: NearMatch, { isExcepted, exactCopies }: MatchOptions): boolean {
  const { finding, pair } = match;
  return !(
    (exactCopies !== 'reported' && isLeftToCloneAnalyzer(finding, pair)) ||
    isTypeSpecialized(finding, pair) ||
    isObjectContractBoilerplate(finding, pair) ||
    isPlatformVariant(pair) ||
    pair.some(({ file }) => isExcepted(RULE_IDS.nearDuplicate, file)) ||
    isSeparateRustPair(match)
  );
}

function identifiedUnits(units: readonly FactUnit[]) {
  return new Map(units.map((unit) => [unitIdOf(unit), { ...unit, id: unitIdOf(unit) }]));
}

export function nearDuplicateMatches(
  units: readonly FactUnit[],
  options: MatchOptions,
): NearMatch[] {
  const byId = identifiedUnits(units);
  const failed: SkippedPair[] = [];
  const identified = units.map((unit) => ({ ...unit, id: unitIdOf(unit) }));
  const findings = (options.search ?? findNearDuplicates)(identified, {
    onSkipped: (skipped) => failed.push(skipped),
    proveLogic: options.proveLogic,
    withoutEngine: options.withoutEngine ?? 'javascript',
  });
  if (options.onSkipped === undefined) {
    warnOfSkipped(failed);
  } else {
    failed.forEach(options.onSkipped);
  }
  return findings
    .map((finding) => ({ finding, pair: sides(finding, byId) }))
    .filter((match) => isReported(match, options));
}

function copyCheck(units: readonly FactUnit[], options: MatchOptions): CopyCheck {
  const byId = identifiedUnits(units);
  const equalUnits = equalUnitsCheck();
  return (first, other) => {
    const finding = equalUnits(present(byId.get(first)), present(byId.get(other)));
    const match = finding && { finding, pair: sides(finding, byId) };
    return match !== undefined && isReported(match, options) ? match : undefined;
  };
}

export function nearDuplicateFindings(
  units: readonly FactUnit[],
  { analyzerName, isExcepted }: RuleContext,
  search: NearDuplicateSearch = {},
): Finding[] {
  const options = { ...search, isExcepted };
  const skipped: SkippedPair[] = [];
  const matches = nearDuplicateMatches(units, {
    ...options,
    onSkipped: (pair) => skipped.push(pair),
  });
  return [
    ...oncePerCopy(matches, copyCheck(units, options)).map(({ finding, pair }) =>
      nearDuplicateFinding(finding, { pair, analyzerName }),
    ),
    ...crashFindings(
      skipped.filter((pair) => !isExceptedPair(pair, isExcepted)).map(skippedCrash),
      analyzerName,
    ),
  ];
}
