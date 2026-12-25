import {
  RULE_CHOICES,
  ruleChoicesOf,
} from '../../../../shared/project-rules/families/rule-choices.mts';
import { forbid, without, type JsonSchema } from '../schema-parts.mts';

const RULES_WITH_CHOICES = RULE_CHOICES.map(({ rule }) => rule);

function acceptSchema(accept: Readonly<Record<string, string>>): JsonSchema {
  const values = Object.entries(accept).map(([value, meaning]) => `"${value}" (${meaning})`);
  return {
    description: `What is enough for the rule to stay silent: ${values.join(', ')}. An empty list goes back to the default, where neither is enough.`,
    type: 'array',
    uniqueItems: true,
    items: { enum: Object.keys(accept) },
  };
}

export const rules = {
  description: 'Settings of single rules, by rule id.',
  type: 'object',
  additionalProperties: false,
  properties: Object.fromEntries(
    RULE_CHOICES.map(({ rule, accept }) => [
      rule,
      {
        description: `Settings of ${rule}.`,
        type: 'object',
        additionalProperties: false,
        required: ['accept'],
        properties: { accept: acceptSchema(accept) },
      },
    ]),
  ),
};

export function rulesFor(preset: string): JsonSchema {
  const available = ruleChoicesOf(preset).map(({ rule }) => rule);
  const forbidden = without(available, RULES_WITH_CHOICES);
  return forbidden.length === 0 ? {} : { rules: { properties: forbid(forbidden) } };
}
