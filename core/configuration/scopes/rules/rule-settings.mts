import { configError } from '../../../../shared/config.mts';
import { suggestionOrAllowed } from '../../../../shared/messages/closest-match.mts';
import {
  type RuleChoice,
  ruleChoicesOf,
} from '../../../../shared/project-rules/families/rule-choices.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { isPlainObject } from '../../views/config-views.mts';

const ACCEPT = 'accept';

function validateAccept(accept: unknown, label: string, choice: RuleChoice): void {
  const allowed = Object.keys(choice.accept);
  if (!Array.isArray(accept) || accept.length === 0) {
    throw configError(`"${label}" must be a non-empty array of: ${allowed.join(', ')}`);
  }
  const values: readonly unknown[] = accept;
  const unknown = values.find((value) => !allowed.some((name) => name === value));
  if (unknown !== undefined || values.includes(undefined)) {
    throw configError(
      `unknown value "${textOf(unknown)}" in "${label}"${suggestionOrAllowed(textOf(unknown), allowed, 'Allowed values')}`,
    );
  }
  if (new Set(values).size !== values.length) {
    throw configError(`"${label}" must not contain duplicates`);
  }
}

function validateSettings(settings: unknown, label: string, choice: RuleChoice): void {
  if (!isPlainObject(settings)) {
    throw configError(`"${label}" must be an object such as { "${ACCEPT}": [...] }`);
  }
  const unknown = Object.keys(settings).find((key) => key !== ACCEPT);
  if (unknown !== undefined) {
    throw configError(`unknown key "${unknown}" in "${label}". Allowed keys: ${ACCEPT}`);
  }
  validateAccept(settings[ACCEPT], `${label}.${ACCEPT}`, choice);
}

export function validateRules(rules: unknown, key: string, preset = 'typescript'): void {
  if (!isPlainObject(rules)) {
    throw configError(`"${key}" must be an object of settings by rule id`);
  }
  const choices = new Map(ruleChoicesOf(preset).map((choice) => [choice.rule, choice]));
  for (const [rule, settings] of Object.entries(rules)) {
    const choice = choices.get(rule);
    if (choice === undefined) {
      const known = [...choices.keys()];
      const hint =
        known.length === 0
          ? `. No rule of the ${preset} preset has settings`
          : suggestionOrAllowed(rule, known, 'Rules with settings');
      throw configError(`"${key}" names "${rule}", which has no settings${hint}`);
    }
    validateSettings(settings, `${key}.${rule}`, choice);
  }
}
