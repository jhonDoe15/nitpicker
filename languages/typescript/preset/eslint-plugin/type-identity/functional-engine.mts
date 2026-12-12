export const ENGINE_FUNCTIONAL_RULES: ReadonlySet<string> = new Set([
  'functional/no-classes',
  'functional/no-let',
  'functional/no-this-expressions',
]);

/** A functional rule the engine runs: one of its ports, given with its default options alone. */
export function isFunctionalRuleOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  return ENGINE_FUNCTIONAL_RULES.has(ruleId) && (!Array.isArray(setting) || setting.length <= 1);
}
