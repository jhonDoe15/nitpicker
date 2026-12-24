import { describe, expect, it } from 'vitest';
import { PRESET_IDS, type PresetId } from '../../languages/presets.mts';
import { RULE_IDS, SHARED_EXCEPTION_RULES } from '../../policy.mts';
import { isUnreportedBy, rulesReportedBy, rulesUnreportedBy } from './preset-rules.mts';

function presetsReporting(rule: string): readonly PresetId[] {
  return PRESET_IDS.filter((preset) => !isUnreportedBy(preset, rule));
}

describe('the rules a preset reports', () => {
  it.each([
    ['refused-member', ['typescript', 'javascript', 'java']],
    ['shallow-module', ['typescript', 'javascript', 'java', 'rust']],
    ['integer-slip', ['java', 'kotlin', 'go']],
    ['function-lines-limit', [...PRESET_IDS]],
  ])('takes an exception for %s only where it runs', (rule, presets) => {
    expect(presetsReporting(rule)).toEqual(presets);
  });

  it('takes a TypeScript rule with the JavaScript preset, which reads TypeScript files too', () => {
    expect(presetsReporting(RULE_IDS.lossyJsonType)).toEqual(['typescript', 'javascript']);
  });

  it('takes a rule the Kotlin preset reports for the Java sources of a build', () => {
    expect(presetsReporting(RULE_IDS.unreadSetting)).toContain('kotlin');
  });

  it('leaves rules outside the catalog and unknown presets to the other checks', () => {
    expect([isUnreportedBy('kotlin', 'pmd/UnusedLocal'), isUnreportedBy('cobol', 'x')]).toEqual([
      false,
      false,
    ]);
    expect(isUnreportedBy(undefined, 'integer-slip')).toBe(false);
  });

  it.each(PRESET_IDS)('splits the shared rules of %s in two', (preset) => {
    const unreported = new Set(rulesUnreportedBy(preset));

    expect(rulesReportedBy(preset, SHARED_EXCEPTION_RULES)).toEqual(
      SHARED_EXCEPTION_RULES.filter((rule) => !unreported.has(rule)),
    );
  });
});
