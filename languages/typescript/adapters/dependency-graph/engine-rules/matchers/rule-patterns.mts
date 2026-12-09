import { fieldOf } from '../../../../../../shared/values/readers.mts';

export type Fields = Record<string, unknown>;

export type Restriction = Readonly<Record<string, unknown>>;

export type Rule = Readonly<Record<string, unknown>> & {
  readonly from?: Restriction;
  readonly to?: Restriction;
  readonly module?: Restriction;
};

export type Patterns = {
  readonly regExp: (pattern: unknown) => RegExp;
};

export function patternCache(): Patterns {
  const cache = new Map<unknown, RegExp>();

  return {
    regExp(pattern) {
      const known = cache.get(pattern);

      if (known !== undefined) {
        return known;
      }

      const created = pattern instanceof RegExp ? new RegExp(pattern) : new RegExp(String(pattern));

      cache.set(pattern, created);

      return created;
    },
  };
}

export function restrictionOf(rule: Rule, key: 'from' | 'to' | 'module'): Restriction {
  const value = rule[key];

  if (value === undefined) {
    throw new TypeError(`Cannot read the ${key} of rule ${String(rule['name'])}`);
  }

  return value;
}

export function ownsKey(value: unknown, key: string): boolean {
  return typeof value === 'object' && value !== null && Object.hasOwn(value, key);
}

export function extractGroups(
  patterns: Patterns,
  restriction: unknown,
  actualPath: unknown,
): string[] {
  const pattern = fieldOf(restriction, 'path');

  if (!pattern) {
    return [];
  }

  const match = patterns.regExp(pattern).exec(String(actualPath));

  return match !== null && match.length > 1
    ? match.filter((group): group is string => typeof group === 'string')
    : [];
}

export function replaceGroupPlaceholders(pattern: unknown, groups: readonly string[]): unknown {
  return groups.reduce<unknown>(
    (all, group, index) => String(all).replaceAll(`$${String(index)}`, group),
    pattern,
  );
}

export function matchesPath(patterns: Patterns, restriction: Restriction, text: unknown): boolean {
  return !restriction['path'] || patterns.regExp(restriction['path']).test(String(text));
}

export function matchesPathNot(
  patterns: Patterns,
  restriction: Restriction,
  text: unknown,
): boolean {
  return !(restriction['pathNot'] && patterns.regExp(restriction['pathNot']).test(String(text)));
}

export function matchesToPath(
  patterns: Patterns,
  rule: Rule,
  { text, groups }: { readonly text: unknown; readonly groups: readonly string[] },
): boolean {
  const pattern = restrictionOf(rule, 'to')['path'];

  return !pattern || patterns.regExp(replaceGroupPlaceholders(pattern, groups)).test(String(text));
}

export function matchesToPathNot(
  patterns: Patterns,
  rule: Rule,
  { text, groups }: { readonly text: unknown; readonly groups: readonly string[] },
): boolean {
  const pattern = restrictionOf(rule, 'to')['pathNot'];

  return !(
    pattern && patterns.regExp(replaceGroupPlaceholders(pattern, groups)).test(String(text))
  );
}
