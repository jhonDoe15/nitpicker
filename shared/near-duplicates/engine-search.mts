import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../processes/run-folder/run-folder.mts';
import { writeLines } from '../filesystem.mts';
import { findEngine } from '../engine/engine-binary.mts';
import { engineEnvironment } from '../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../engine/engine-rows.mts';
import { runEngineSync } from '../engine/engine-run.mts';
import { requiredSwitchCheck, type Environment } from '../processes/environment.mts';
import { javascriptOracle } from '../engine/notices/javascript-oracle.mts';
import { NO_ENGINE_REASON } from '../engine/notices/engine-notices.mts';
import { noteEngineFailure, noteMissingEngine } from '../engine/notices/notice-scope.mts';
import { canonicalTree } from './canonical/canonical.mts';
import { logicPairs } from './proof/candidates.mts';
import { inlinedTrees } from './proof/inline.mts';
import { matchMasks } from './search/tokens.mts';
import { compareText } from './tree/keys.mts';
import { present } from './tree/nodes.mts';
import type { NearUnit, PreparedUnit, TreeNode } from './tree/tree-types.mts';

type Pair = [PreparedUnit, PreparedUnit];
type ReadTrees = readonly (PreparedUnit | undefined)[];
type Searched = {
  readonly size: number;
  readonly rewritten?: unknown;
  readonly plainKey?: string;
  readonly tree?: TreeNode;
};
export type SearchedList = { readonly members: number[]; readonly pairs: [number, number][] };

type OutputLine = Searched & Partial<SearchedList>;

const parseLine: (text: string) => OutputLine = JSON.parse;

export type SearchedSets = {
  readonly variants: Map<string, PreparedUnit>;
  readonly originalPairs: Pair[];
  readonly mixedPairs: Pair[];
};

const NEAR_DUPLICATE_STEP = {
  step: 'near-duplicate-search',
  tool: 'structure',
  label: 'the JavaScript near-duplicate search',
  unchecked: 'The near-duplicate check',
};

const UNANSWERED_SETS: SearchedSets = {
  variants: new Map(),
  originalPairs: [],
  mixedPairs: [],
};

export type KeptTree = Searched & { readonly of: number; readonly variant: boolean };

export type KeptFunctions = {
  readonly units: readonly NearUnit[];
  readonly trees: readonly KeptTree[];
  readonly lists: readonly SearchedList[];
};

type Search = {
  readonly environment: Environment;
  readonly withoutEngine: 'notice' | 'javascript';
};

const SWITCH = 'NITPICKER_NEAR_DUPLICATE_ENGINE';
const SWITCHED_OFF = `the near-duplicate engine is off (${SWITCH}=off)`;
const TIME_LIMIT_MS = 30 * 60 * 1000;
const NO_MASKS = matchMasks([]);

const checkOptional = requiredSwitchCheck(SWITCH);

function checkTreesOptional(
  environment: Environment,
  reason: string,
  trees: readonly TreeNode[],
): void {
  if (environment[SWITCH] === 'required') {
    for (const tree of trees) {
      canonicalTree(tree);
    }
  }
  checkOptional(environment, reason);
}

function preparedOf(unit: NearUnit, searched: Searched | undefined): PreparedUnit | undefined {
  if (searched?.tree === undefined) {
    return undefined;
  }
  return {
    unit,
    tree: searched.tree,
    rewritten: searched.rewritten === true,
    plainKey: searched.plainKey ?? '',
    size: searched.size,
    tokens: [],
    bag: new Map(),
    masks: NO_MASKS,
  };
}

function pairsOf(list: ReadTrees, found: readonly [number, number][]): Pair[] {
  const count = list.length;
  const keys = new Set([
    ...found.map(([first, second]) => first * count + second),
    ...logicPairs(list, () => true),
  ]);
  return [...keys]
    .sort((left, right) => left - right)
    .map((key) => [present(list[Math.floor(key / count)]), present(list[key % count])]);
}

function writeInput(
  file: string,
  values: readonly unknown[],
  environment: Environment,
): string | undefined {
  try {
    writeLines(file, values, (value) => JSON.stringify(value));
    return undefined;
  } catch (error) {
    const reason = `its input could not be written: ${String(error)}`;
    checkOptional(environment, reason, error);
    return reason;
  }
}

function runSearch(
  units: readonly NearUnit[],
  header: unknown,
  { binary, environment }: { readonly binary: string; readonly environment: Environment },
): OutputLine[] | string {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-near-'));
  try {
    const input = path.join(folder, 'units.jsonl');
    const out = path.join(folder, 'out.jsonl');
    const unwritten = writeInput(input, [header, ...units.map(({ tree }) => tree)], environment);
    if (unwritten !== undefined) {
      return unwritten;
    }
    const { status, stderr } = runEngineSync(
      ['near-duplicate-search', '--in', input, '--out', out],
      {
        binary,
        timeoutMs: TIME_LIMIT_MS,
      },
    );
    if (status !== 0) {
      const reason = `near-duplicate-search ended with status ${String(status)}: ${stderr.trim()}`;
      checkTreesOptional(
        environment,
        reason,
        units.map(({ tree }) => tree),
      );
      return reason;
    }
    return [...readEngineLinesSync(out, parseLine)];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

type EngineChoice =
  | { readonly binary: string; readonly missing?: undefined }
  | { readonly binary?: undefined; readonly missing?: string };

function engineFor(sorted: readonly NearUnit[], environment: Environment): EngineChoice {
  if (environment[SWITCH] === 'off') {
    return { missing: SWITCHED_OFF };
  }
  const binary = findEngine(environment);
  if (binary === undefined || new Set(sorted.map(({ id }) => id)).size !== sorted.length) {
    checkOptional(environment, 'it cannot run');
    return binary === undefined ? { missing: NO_ENGINE_REASON } : {};
  }
  return { binary };
}

function unanswered(
  { withoutEngine }: Search,
  reason: string,
  failed: boolean,
): SearchedSets | undefined {
  if (withoutEngine === 'javascript') {
    return undefined;
  }
  if (failed) {
    noteEngineFailure(NEAR_DUPLICATE_STEP, `the engine failed: ${reason}`);
  } else {
    noteMissingEngine(NEAR_DUPLICATE_STEP, reason);
  }
  return UNANSWERED_SETS;
}

function searchHeader(sorted: readonly NearUnit[], varied: readonly NearUnit[]): unknown {
  const variantAt = new Map(varied.map((unit, index) => [unit.id, sorted.length + index]));
  const choices = sorted.map((unit, index) => [variantAt.get(unit.id) ?? index, index]);
  return { lists: [sorted.map((_, index) => [index]), choices] };
}

function listed(
  prepared: ReadTrees,
  line: Partial<SearchedList> | undefined,
): { readonly list: ReadTrees; readonly pairs: [number, number][] } {
  const { members = [], pairs = [] } = present(line);
  return { list: members.map((index) => prepared[index]), pairs };
}

function setsOf(
  sorted: readonly NearUnit[],
  varied: readonly NearUnit[],
  lines: readonly OutputLine[],
): SearchedSets {
  const all = [...sorted, ...varied];
  return setsIn(
    all.map((unit, index) => preparedOf(unit, lines[index])),
    (index) => index >= sorted.length,
    lines.slice(all.length),
  );
}

function setsIn(
  prepared: ReadTrees,
  isVariant: (index: number) => boolean,
  [originalLine, mixedLine]: readonly Partial<SearchedList>[],
): SearchedSets {
  const originals = listed(prepared, originalLine);
  const mixed = listed(prepared, mixedLine);
  const variants = new Map(
    prepared.flatMap((unit, index) =>
      unit !== undefined && isVariant(index) ? [[unit.unit.id, unit] as const] : [],
    ),
  );
  return {
    variants,
    originalPairs: pairsOf(originals.list, originals.pairs),
    mixedPairs: variants.size === 0 ? [] : pairsOf(mixed.list, mixed.pairs),
  };
}

export function keptSets(
  { units, trees, lists }: KeptFunctions,
  environment: Environment,
): SearchedSets {
  if (environment[SWITCH] === 'off') {
    noteMissingEngine(NEAR_DUPLICATE_STEP, SWITCHED_OFF);
    return UNANSWERED_SETS;
  }
  return setsIn(
    trees.map((tree) => preparedOf(present(units[tree.of]), tree)),
    (index) => trees[index]?.variant === true,
    lists,
  );
}

export function searchedSets(
  units: readonly NearUnit[],
  {
    environment = engineEnvironment(),
    withoutEngine = 'javascript',
    searched,
  }: Partial<Search> & { readonly searched?: SearchedSets | undefined } = {},
): SearchedSets | undefined {
  if (searched !== undefined) {
    return searched;
  }
  if (javascriptOracle() || units.length === 0) {
    return undefined;
  }
  const search = { environment, withoutEngine };
  const sorted = sortedUnits(units);
  const trees = inlinedTrees(units);
  const { binary, missing } = engineFor(sorted, environment);
  if (missing !== undefined) {
    return unanswered(search, missing, false);
  }
  if (binary === undefined) {
    return undefined;
  }
  const varied = sorted.flatMap((unit) => {
    const tree = trees.get(unit.id);
    return tree === undefined ? [] : [{ ...unit, tree }];
  });
  const lines = runSearch([...sorted, ...varied], searchHeader(sorted, varied), {
    binary,
    environment,
  });
  return typeof lines === 'string'
    ? unanswered(search, lines, true)
    : setsOf(sorted, varied, lines);
}

export function sortedUnits(units: readonly NearUnit[]): NearUnit[] {
  return units.toSorted((left, right) => compareText(left.id, right.id));
}
