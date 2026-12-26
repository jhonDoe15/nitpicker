import { addToGroup } from '../../../lists/lists.mts';
import { listNames } from '../../../messages/messages.mts';
import { compareText } from '../../../near-duplicates/tree/keys.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { Finding } from '../../../values/findings.mts';
import { reuseFinding } from '../../reuse/reuse-finding.mts';
import type { NearMatch, NearSide } from '../near-types.mts';
import { BY_VERSION, versionModule, type VersionModule } from './version-folders.mts';

const EXAMPLES = 2;

type Twin = VersionModule & { readonly unit: NearSide };

function twinsOf({ pair: [here, other] }: NearMatch): Twin[] {
  return [
    { ...versionModule(here.file, other.file), unit: here },
    { ...versionModule(other.file, here.file), unit: other },
  ];
}

function byPlace(left: Twin, right: Twin): number {
  return compareText(left.unit.name, right.unit.name) || left.unit.start - right.unit.start;
}

function familyFinding(family: string, twins: readonly Twin[], analyzerName: string): Finding {
  const modules = [...new Set(twins.map(({ module }) => module))].sort(BY_VERSION.compare);
  const newest = present(modules.at(-1));
  const copies = twins.filter(({ module }) => module === newest).toSorted(byPlace);
  const names = [...new Set(copies.map(({ unit }) => unit.name))];
  const { unit } = present(copies[0]);
  const count = names.length === 1 ? '1 function' : `${String(names.length)} functions`;
  const users = modules.length === 2 ? 'both' : `all ${String(modules.length)}`;
  return reuseFinding(analyzerName, {
    key: 'nearDuplicate',
    path: unit.file,
    identity: `near-duplicate:${family}#versions`,
    symbol: unit.name,
    line: unit.start,
    values: {
      name: newest,
      other: listNames(modules.slice(0, -1)),
      difference: `in ${count}, such as ${listNames(names.slice(0, EXAMPLES))}`,
      fix: `Move what they share into one module that ${users} use, and keep only the differences in each.`,
    },
  });
}

export function versionModuleFindings(
  matches: readonly NearMatch[],
  analyzerName: string,
): Finding[] {
  const families = new Map<string, Twin[]>();
  for (const twin of matches.flatMap(twinsOf)) {
    addToGroup(families, twin.family, twin);
  }
  return [...families]
    .toSorted(([left], [right]) => compareText(left, right))
    .map(([family, twins]) => familyFinding(family, twins, analyzerName));
}
