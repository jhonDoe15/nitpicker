import { addToGroup } from '../../../lists/lists.mts';
import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import { quoted } from '../design-finding.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import { listSites, siteText } from '../design-index.mts';
import type { Finding } from '../../../values/findings.mts';
import type {
  DesignCallable,
  DesignFinding,
  DesignIndex,
  DesignType,
} from '../typed/design-types.mts';

type ClumpSite = { readonly callable: DesignCallable; readonly keys: string[] };
type Clump = { readonly keys: readonly string[]; readonly support: readonly ClumpSite[] };

const RULE = DESIGN_RULE_IDS.dataClump;
const CLUMP_SIZE = 3;
const MIN_SITES = 3;
const MIN_MODULES = 2;
const MAX_PARAMS = 8;
const NUMERIC_TYPES = new Set([
  'number',
  'bigint',
  'int',
  'long',
  'short',
  'byte',
  'float',
  'double',
  'complex',
  'Int',
  'Long',
  'Short',
  'Byte',
  'Float',
  'Double',
  'UInt',
  'ULong',
  'UShort',
  'UByte',
  'Integer',
  'Number',
  'int8',
  'int16',
  'int32',
  'int64',
  'uint',
  'uint8',
  'uint16',
  'uint32',
  'uint64',
  'uintptr',
  'float32',
  'float64',
  'complex64',
  'complex128',
  'rune',
]);
const COORDINATE_NAMES = new Set(
  ['x', 'y', 'z', 'w', 'r', 'g', 'b', 'a', 'h', 's', 'l', 'v', 'i', 'j', 'k', 'n', 'm'].concat([
    'lat',
    'lng',
    'lon',
    'alt',
    'width',
    'height',
    'depth',
    'dx',
    'dy',
    'dz',
  ]),
);

const TEXT_TYPES = new Set(['string', 'str', 'String']);
const SCANNED_TEXT = /^(?:text|source|code|content|contents|input|haystack|str)$/iu;
const SCAN_DELIMITER =
  /^(?:pair|open|close|opener|closer|brackets?|delimiters?|separator|quote|needle)$/iu;
const SCAN_POSITION =
  /^(?:(?:open|close|start|end|from|to|begin)(?:Index|Offset|_index|_offset)?|index|offset|pos|position|at|cursor)$/iu;

function parameterKeys(callable: DesignCallable): string[] {
  return (callable.params ?? [])
    .slice(0, MAX_PARAMS)
    .flatMap(({ name, type, variadic, pattern }) =>
      name !== '_' && type !== undefined && !variadic && !pattern ? [`${name}: ${type}`] : [],
    )
    .sort();
}

function triples(keys: readonly string[]): [string, string, string][] {
  return keys.flatMap((a, first) =>
    keys
      .slice(first + 1)
      .flatMap((b, second) =>
        keys.slice(first + second + 2).map((c): [string, string, string] => [a, b, c]),
      ),
  );
}

function isNumericKernel(keys: readonly string[]): boolean {
  return keys.every((key) => {
    const [name = '', type = ''] = key.split(': ');
    return NUMERIC_TYPES.has(type) && COORDINATE_NAMES.has(name.toLowerCase());
  });
}

function isTextScan(keys: readonly string[]): boolean {
  const parts = keys.map((key) => key.split(': '));
  const texts = parts.filter(([, type = '']) => TEXT_TYPES.has(type)).map(([name = '']) => name);
  const numbers = parts.filter(([, type = '']) => NUMERIC_TYPES.has(type));
  return (
    texts.length + numbers.length === parts.length &&
    numbers.length > 0 &&
    numbers.every(([name = '']) => SCAN_POSITION.test(name)) &&
    texts.some((name) => SCANNED_TEXT.test(name)) &&
    texts.every((name) => SCANNED_TEXT.test(name) || SCAN_DELIMITER.test(name))
  );
}

function candidateSets(sites: readonly ClumpSite[]): string[][] {
  const supporters = new Map<string, ClumpSite[]>();
  for (const site of sites) {
    for (const triple of triples(site.keys)) {
      const key = triple.join('\0');
      addToGroup(supporters, key, site);
    }
  }
  const sets = new Map<string, string[]>();
  for (const group of supporters.values()) {
    const shared = present(group[0]).keys.filter((key) =>
      group.every((site) => site.keys.includes(key)),
    );
    sets.set(shared.join('\0'), shared);
  }
  return [...sets.values()].toSorted((left, right) => right.length - left.length);
}

function supportOf(keys: readonly string[], sites: readonly ClumpSite[]): ClumpSite[] {
  return sites.filter((site) => keys.every((key) => site.keys.includes(key)));
}

function existingOwner(keys: readonly string[], index: DesignIndex): DesignType | undefined {
  const names = keys.map((key) => key.slice(0, key.indexOf(': ')));
  return index.types.find(({ kind, fields = [], supertypes = [] }) => {
    const fieldNames = new Set(fields.map((field) => field.name));
    return (
      (kind === 'data' || kind === 'class') &&
      supertypes.length === 0 &&
      fieldNames.size === names.length &&
      names.every((name) => fieldNames.has(name))
    );
  });
}

function clumpFinding(
  { keys, support }: Clump,
  { index, finding }: { readonly index: DesignIndex; readonly finding: DesignFinding },
): Finding[] {
  const ordered = support.toSorted(
    (left, right) =>
      left.callable.file.localeCompare(right.callable.file) ||
      left.callable.line - right.callable.line,
  );
  const first = present(ordered[0]);
  const owner = existingOwner(keys, index);
  const ownerText =
    owner === undefined
      ? 'Give them one value type that owns their rules'
      : `Use ${owner.name}, which already has these fields,`;
  return finding({
    rule: RULE,
    path: first.callable.file,
    identity: keys.join(', '),
    line: first.callable.line,
    message: [
      `The parameters ${quoted(keys)} travel together through ${String(support.length)} functions:`,
      `${listSites(ordered.map(({ callable }) => siteText(callable, index)))}.`,
      `${ownerText} and pass that instead.`,
    ].join(' '),
  });
}

export function dataClumpFindings(index: DesignIndex, finding: DesignFinding): Finding[] {
  const sites = index.callables
    .filter(({ exported, entry }) => exported && entry !== true)
    .filter((callable) => !index.isPublished(callable))
    .map((callable) => ({ callable, keys: parameterKeys(callable) }))
    .filter(({ keys }) => keys.length >= CLUMP_SIZE);
  const reported: Clump[] = [];
  for (const keys of candidateSets(sites)) {
    const support = supportOf(keys, sites);
    const modules = new Set(support.map(({ callable }) => callable.file)).size;
    const covered = reported.some(({ keys: wider }) => keys.every((key) => wider.includes(key)));
    if (
      support.length >= MIN_SITES &&
      modules >= MIN_MODULES &&
      !covered &&
      !isNumericKernel(keys) &&
      !isTextScan(keys)
    ) {
      reported.push({ keys, support });
    }
  }
  return reported.flatMap((clump) => clumpFinding(clump, { index, finding }));
}
