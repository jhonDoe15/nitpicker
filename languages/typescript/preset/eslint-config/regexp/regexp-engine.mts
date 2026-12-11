import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';

export const ENGINE_REGEXP_RULES: ReadonlySet<string> = new Set([
  'regexp/confusing-quantifier',
  'regexp/no-contradiction-with-assertion',
  'regexp/no-dupe-characters-character-class',
  'regexp/no-empty-alternative',
  'regexp/no-empty-capturing-group',
  'regexp/no-empty-group',
  'regexp/no-empty-lookarounds-assertion',
  'regexp/no-escape-backspace',
  'regexp/no-extra-lookaround-assertions',
  'regexp/no-misleading-capturing-group',
  'regexp/no-obscure-range',
  'regexp/no-optional-assertion',
  'regexp/no-potentially-useless-backreference',
  'regexp/no-trivially-nested-assertion',
  'regexp/no-trivially-nested-quantifier',
  'regexp/no-useless-assertions',
  'regexp/no-useless-backreference',
  'regexp/no-useless-character-class',
  'regexp/no-useless-lazy',
  'regexp/no-useless-quantifier',
  'regexp/no-useless-range',
  'regexp/no-useless-set-operand',
  'regexp/no-useless-string-literal',
  'regexp/no-useless-two-nums-quantifier',
  'regexp/no-zero-quantifier',
  'regexp/optimal-lookaround-quantifier',
  'regexp/optimal-quantifier-concatenation',
  'regexp/prefer-predefined-assertion',
  'regexp/simplify-set-operations',
]);

const BUILT_IN_OBJECTS = ['RegExp', 'globalThis'];
const DECLARED_OBJECTS = ['global', 'self', 'window'];
const ALPHANUMERIC = '48-57;65-90;97-122';
const ALL = 'all';
const INVALID = 'invalid';
const RANGE_LENGTH = 3;

type Group = { readonly rules: Readonly<Record<string, unknown>>; readonly globals?: unknown };

/** A rule the engine runs: one of its ports, given with no options. */
export function isRegexpRuleOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  return ENGINE_REGEXP_RULES.has(ruleId) && (!Array.isArray(setting) || setting.length <= 1);
}

function isOn(globals: unknown, name: string): boolean {
  return fieldOf(globals, name) !== 'off';
}

function isDeclared(globals: unknown, name: string): boolean {
  return fieldOf(globals, name) !== undefined && isOn(globals, name);
}

function declaredObjects(globals: unknown): string[] {
  return [
    ...BUILT_IN_OBJECTS.filter((name) => isOn(globals, name)),
    ...DECLARED_OBJECTS.filter((name) => isDeclared(globals, name)),
  ];
}

function rangeOf(range: unknown): string {
  if (range === ALL || range === 'alphanumeric') {
    return range === ALL ? ALL : ALPHANUMERIC;
  }
  const characters = typeof range === 'string' ? Array.from(range) : [];
  const [low, dash, high] = characters;
  if (
    characters.length !== RANGE_LENGTH ||
    dash !== '-' ||
    low === undefined ||
    high === undefined
  ) {
    return INVALID;
  }
  return `${String(low.codePointAt(0))}-${String(high.codePointAt(0))}`;
}

function allowedRanges(settings: unknown): string | undefined {
  const given: unknown = fieldOf(fieldOf(settings, 'regexp'), 'allowedCharacterRanges');
  if (!given) {
    return undefined;
  }
  if (typeof given !== 'string' && !Array.isArray(given)) {
    return INVALID;
  }
  const ranges = [];
  for (const range of typeof given === 'string' ? [given] : listOf(given)) {
    const found = rangeOf(range);
    if (found === ALL || found === INVALID) {
      return found;
    }
    ranges.push(found);
  }
  return ranges.join(';');
}

/** The settings the engine's regexp rules read for a file: the global objects ESLint declares, and the ranges
 * no-obscure-range allows. */
export function regexpSettings(
  group: Group & { readonly settings?: unknown },
  chosen: ReadonlySet<string>,
): string[] {
  if (
    !Object.keys(group.rules).some(
      (ruleId) => ENGINE_REGEXP_RULES.has(ruleId) && chosen.has(ruleId),
    )
  ) {
    return [];
  }
  const ranges = allowedRanges(group.settings);
  return [
    `regexp/globals=${declaredObjects(group.globals).join(',')}`,
    ...(ranges === undefined ? [] : [`regexp/allowed-ranges=${ranges}`]),
  ];
}
