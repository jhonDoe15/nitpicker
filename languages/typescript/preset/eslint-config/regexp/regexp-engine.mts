import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';

export const ENGINE_REGEXP_RULES: ReadonlySet<string> = new Set([
  'regexp/confusing-quantifier',
  'regexp/no-empty-alternative',
  'regexp/no-empty-capturing-group',
  'regexp/no-empty-group',
  'regexp/no-empty-lookarounds-assertion',
  'regexp/no-escape-backspace',
  'regexp/no-extra-lookaround-assertions',
  'regexp/no-obscure-range',
  'regexp/no-optional-assertion',
  'regexp/no-potentially-useless-backreference',
  'regexp/no-trivially-nested-assertion',
  'regexp/no-trivially-nested-quantifier',
  'regexp/no-useless-backreference',
  'regexp/no-useless-character-class',
  'regexp/no-useless-quantifier',
  'regexp/no-useless-range',
  'regexp/no-useless-set-operand',
  'regexp/no-useless-string-literal',
  'regexp/no-useless-two-nums-quantifier',
  'regexp/no-zero-quantifier',
]);

const BUILT_IN_OBJECTS = ['RegExp', 'globalThis'];
const DECLARED_OBJECTS = ['global', 'self', 'window'];
const ALPHANUMERIC = '48-57;65-90;97-122';

type Group = { readonly rules: Readonly<Record<string, unknown>>; readonly globals?: unknown };

/** A rule the engine runs: one of its ports, given with no options. */
export function isRegexpRuleOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  return ENGINE_REGEXP_RULES.has(ruleId) && (!Array.isArray(setting) || setting.length <= 1);
}

function declaredObjects(globals: unknown): string[] {
  const on = (name: string) => fieldOf(globals, name) !== 'off';
  const declared = (name: string) => fieldOf(globals, name) !== undefined && on(name);
  return [...BUILT_IN_OBJECTS.filter(on), ...DECLARED_OBJECTS.filter(declared)];
}

function rangeOf(range: unknown): string {
  if (range === 'all' || range === 'alphanumeric') {
    return range === 'all' ? 'all' : ALPHANUMERIC;
  }
  const characters = typeof range === 'string' ? [...range] : [];
  const [low, dash, high] = characters;
  return characters.length === 3 && dash === '-'
    ? `${low?.codePointAt(0)}-${high?.codePointAt(0)}`
    : 'invalid';
}

/** `getAllowedCharRanges` of the plugin, as the engine's `low-high;...` code points, `all`, or `invalid` where the
 * plugin throws. */
function allowedRanges(settings: unknown): string | undefined {
  const given: unknown = fieldOf(fieldOf(settings, 'regexp'), 'allowedCharacterRanges');
  if (!given) {
    return undefined;
  }
  if (typeof given !== 'string' && !Array.isArray(given)) {
    return 'invalid';
  }
  const ranges = [];
  for (const range of typeof given === 'string' ? [given] : listOf(given)) {
    const found = rangeOf(range);
    if (found === 'all' || found === 'invalid') {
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
