import { FAMILY_RULE_IDS } from '../../../project-rules/families/family-rules.mts';
import { listedUpTo } from '../../../text-order/listed-up-to.mts';
import { byText } from '../../../text-order/by-text.mts';
import type { Finding } from '../../../values/findings.mts';
import type { ReuseModule } from '../../facts/typed/reuse-module-types.mts';
import type { FamilyFinding, KeyTable } from '../typed/family-types.mts';
import { keyTables } from './key-tables.mts';

const RULE = FAMILY_RULE_IDS.repeatedKeyTable;
const MIN_KEYS = 3;
const MIN_OTHER_MODULES = 4;
const MAX_MISSING = 2;
const LISTED = 3;

type KeySet = { readonly keys: readonly string[]; readonly files: ReadonlySet<string> };
type Gap = { readonly set: KeySet; readonly missing: readonly string[]; readonly others: string[] };

function fullSets(tables: readonly KeyTable[]): KeySet[] {
  const sets = new Map<string, { readonly keys: string[]; readonly files: Set<string> }>();
  for (const { keys, file } of tables) {
    const sorted = keys.toSorted(byText);
    const id = sorted.join('\0');
    const known = sets.get(id);
    if (known === undefined) {
      sets.set(id, { keys: sorted, files: new Set([file]) });
    } else {
      known.files.add(file);
    }
  }
  return [...sets.values()];
}

function gapOf(table: KeyTable, own: ReadonlySet<string>, set: KeySet): Gap | undefined {
  const missing = set.keys.filter((key) => !own.has(key)).sort(byText);
  const others = [...set.files].filter((file) => file !== table.file).sort(byText);
  const isSubset = table.keys.every((key) => set.keys.includes(key));
  return isSubset &&
    missing.length > 0 &&
    missing.length <= MAX_MISSING &&
    others.length >= MIN_OTHER_MODULES
    ? { set, missing, others }
    : undefined;
}

function closeness(candidate: Gap, current: Gap): number {
  return (
    candidate.others.length - current.others.length ||
    current.missing.length - candidate.missing.length
  );
}

function isCloser(candidate: Gap, current: Gap | undefined): boolean {
  return current === undefined || closeness(candidate, current) > 0;
}

function closestGap(table: KeyTable, sets: readonly KeySet[]): Gap | undefined {
  const own = new Set(table.keys);
  let closest: Gap | undefined;
  for (const set of sets) {
    const gap = gapOf(table, own, set);
    closest = gap !== undefined && isCloser(gap, closest) ? gap : closest;
  }
  return closest;
}

function gapFinding(table: KeyTable, gap: Gap, finding: FamilyFinding): Finding[] {
  const missing = gap.missing.map((key) => `\`${key}\``);
  return finding({
    rule: RULE,
    path: table.file,
    identity: `repeated-key-table:${table.name}:${gap.missing.join(',')}`,
    symbol: table.name,
    line: table.line,
    message: [
      `\`${table.name}\` is keyed by the same names as tables in ${String(gap.others.length)} other modules`,
      `(${listedUpTo(gap.others, LISTED)}), but has no ${missing.join(' or ')}.`,
      'Derive the tables from one registry of these names, so that a new name cannot be missed in one of them.',
    ].join(' '),
  });
}

export function repeatedKeyTableFindings(
  modules: readonly ReuseModule[],
  finding: FamilyFinding,
): Finding[] {
  const tables = modules
    .flatMap(({ definitions }) => definitions.flatMap(keyTables))
    .filter(({ keys }) => keys.length >= MIN_KEYS);
  const sets = fullSets(tables).filter(({ files }) => files.size >= MIN_OTHER_MODULES);
  return tables
    .filter(({ checked, uniform }) => uniform && !checked)
    .flatMap((table) => {
      const gap = closestGap(table, sets);
      return gap === undefined ? [] : gapFinding(table, gap, finding);
    });
}
