import { isDeepStrictEqual } from 'node:util';

export const ENGINE_FUNCTIONAL_RULES: ReadonlySet<string> = new Set([
  'functional/no-classes',
  'functional/no-let',
  'functional/no-this-expressions',
]);

/** The functional rules the engine runs with the compiler's type answers, each with the options it ports. */
export const ENGINE_TYPED_FUNCTIONAL_RULES: ReadonlyMap<string, readonly unknown[]> = new Map([
  [
    'functional/prefer-immutable-types',
    [{ enforcement: 'ReadonlyDeep', variables: { ignoreInFunctions: true } }],
  ],
]);

export function optionsOf(setting: unknown): readonly unknown[] {
  return Array.isArray(setting) ? setting.slice(1) : [];
}

/** A functional rule the engine runs: one of its plain ports given with its default options alone, or a typed
 * port given with exactly the options it ports. */
export function isFunctionalRuleOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  const ported = ENGINE_TYPED_FUNCTIONAL_RULES.get(ruleId);
  if (ported !== undefined) {
    return isDeepStrictEqual(optionsOf(setting), ported);
  }
  return ENGINE_FUNCTIONAL_RULES.has(ruleId) && optionsOf(setting).length === 0;
}

export function isTypedFunctionalRule(ruleId: string): boolean {
  return ENGINE_TYPED_FUNCTIONAL_RULES.has(ruleId);
}
