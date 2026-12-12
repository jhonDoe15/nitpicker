import { existsSync } from 'node:fs';
import path from 'node:path';
import { configError, validateProjectRelativePath } from '../config.mts';
import { RULES_FOLDER } from './rule-files.mts';

export const CUSTOM_RULES_ANALYZER = 'custom-rules';
export const RULE_PRESETS: readonly (string | undefined)[] = [
  undefined,
  'typescript',
  'javascript',
  'java',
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
    throw configError(`"${key}" works with the typescript, javascript and java presets only`);
  }
}

/** A note when the project has a rule folder that its preset does not read. */
export function ignoredRulesNotes(preset: string | undefined, projectRoot: string): string[] {
  if (RULE_PRESETS.includes(preset) || !existsSync(path.join(projectRoot, RULES_FOLDER))) {
    return [];
  }
  return [
    `${RULES_FOLDER}/ is not read with the ${String(preset)} preset: ` +
      'custom rule files run with the typescript, javascript and java presets.',
  ];
}
