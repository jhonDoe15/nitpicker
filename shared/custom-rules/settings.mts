import { configError, validateProjectRelativePath } from '../config.mts';

export const CUSTOM_RULES_ANALYZER = 'custom-rules';
export const RULE_PRESETS: readonly (string | undefined)[] = [
  undefined,
  'typescript',
  'javascript',
];

/** `customRules`: rule files or folders inside the project, read with `.nitpicker/rules/`. */
export function validateCustomRules(value: unknown, key: string, preset: string | undefined): void {
  if (!Array.isArray(value) || value.length === 0) {
    throw configError(`"${key}" must be a non-empty array of rule files or folders`);
  }
  for (const [index, entry] of value.entries()) {
    validateProjectRelativePath(entry, `${key}[${String(index)}]`);
  }
  if (!RULE_PRESETS.includes(preset)) {
    throw configError(`"${key}" works with the typescript and javascript presets only`);
  }
}
