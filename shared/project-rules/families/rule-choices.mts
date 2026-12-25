import { PROJECT_CHECK_RULE_IDS } from './project-check-rules.mts';
import { fieldOf, textsOf } from '../../values/readers.mts';

export type RuleChoice = {
  readonly rule: string;
  readonly presets: readonly string[];
  readonly accept: Readonly<Record<string, string>>;
};

export const RULE_CHOICES: readonly RuleChoice[] = [
  {
    rule: PROJECT_CHECK_RULE_IDS.failedReadAsEmpty,
    presets: ['typescript', 'javascript'],
    accept: {
      log: 'a log line, or a report to an error service, about the failure',
      report: 'a report to an error service such as Sentry; a plain log line is still not enough',
    },
  },
];

export function ruleChoicesOf(preset: string): readonly RuleChoice[] {
  return RULE_CHOICES.filter(({ presets }) => presets.includes(preset));
}

export function acceptedBy(rules: unknown, rule: string): readonly string[] {
  return textsOf(fieldOf(fieldOf(rules, rule), 'accept'));
}
