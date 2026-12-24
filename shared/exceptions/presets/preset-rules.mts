import { isPresetId, PRESET_DESCRIPTORS, type PresetId } from '../../languages/presets.mts';
import { RULES, RULE_IDS } from '../../policy.mts';
import { enforcementOf } from '../../project-rules/fact-rules.mts';

const COLUMNS = new Map(RULES.map(({ id, enforcedBy }) => [id, enforcedBy]));
const REPORTED_FOR_JAVA_SOURCES: Partial<Record<PresetId, readonly string[]>> = {
  kotlin: [RULE_IDS.unreadSetting],
};

function presetsBeside(preset: PresetId): readonly PresetId[] {
  const { language, checks } = PRESET_DESCRIPTORS[preset];
  return language === 'typescript' ? checks : [preset];
}

export function isUnreportedBy(preset: string | undefined, rule: string): boolean {
  const columns = COLUMNS.get(rule);
  if (columns === undefined || !isPresetId(preset)) {
    return false;
  }
  return (
    REPORTED_FOR_JAVA_SOURCES[preset]?.includes(rule) !== true &&
    presetsBeside(preset).every((each) => enforcementOf(columns, each) === false)
  );
}

export function rulesReportedBy(preset: PresetId, rules: readonly string[]): string[] {
  return rules.filter((rule) => !isUnreportedBy(preset, rule));
}

export function rulesUnreportedBy(preset: PresetId): string[] {
  return [...COLUMNS.keys()].filter((rule) => isUnreportedBy(preset, rule));
}
