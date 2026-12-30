import type { Linter } from 'eslint';

type Setting = Linter.RuleEntry<unknown[]>;

const SEVERITIES: ReadonlySet<unknown> = new Set([0, 1, 2, 'off', 'warn', 'error']);

function settingsOf({ rules }: Linter.Config): [string, Setting | undefined][] {
  return Object.entries(rules ?? {});
}

function isAccepted([, setting]: readonly [string, unknown]): boolean {
  return SEVERITIES.has(Array.isArray(setting) ? setting[0] : setting);
}

function mergedSetting(earlier: Setting | undefined, setting: Setting): Setting {
  const [severity, ...options] = Array.isArray(setting) ? setting : [setting];
  return options.length === 0 && Array.isArray(earlier) ? [severity, ...earlier.slice(1)] : setting;
}

function mergedRules(entries: readonly Linter.Config[]): Record<string, Setting> {
  const merged = new Map<string, Setting>();
  for (const [ruleId, setting] of entries.flatMap(settingsOf)) {
    if (setting !== undefined) {
      merged.set(ruleId, mergedSetting(merged.get(ruleId), setting));
    }
  }
  return Object.fromEntries(merged);
}

/**
 * The entries that apply to a file, with the rules of all of them in a last entry of their own. ESLint copies the
 * options of every rule again for each entry it merges. Entries with a setting that ESLint rejects stay as they are,
 * so that it names the mistake.
 */
export function withRulesMerged(entries: readonly Linter.Config[]): Linter.Config[] {
  return entries.flatMap(settingsOf).every(isAccepted)
    ? [
        ...entries.map((entry) => (entry.rules === undefined ? entry : { ...entry, rules: {} })),
        { rules: mergedRules(entries) },
      ]
    : [...entries];
}
