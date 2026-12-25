import { PROJECT_CHECK_RULE_IDS } from './project-check-rules.mts';
import { fieldOf, fieldsOf, textsOf } from '../../values/readers.mts';

export type RuleChoice = {
  readonly rule: string;
  readonly presets: readonly string[];
  readonly accept: Readonly<Record<string, string>>;
  readonly covers: Readonly<Record<string, readonly string[]>>;
};

export const RULE_CHOICES: readonly RuleChoice[] = [
  {
    rule: PROJECT_CHECK_RULE_IDS.failedReadAsEmpty,
    presets: ['typescript', 'javascript'],
    accept: {
      log: 'a log line, or a report to an error service, about the failure',
      report: 'a report to an error service such as Sentry; a plain log line is still not enough',
    },
    covers: { log: ['report'] },
  },
];

export function ruleChoicesOf(preset: string): readonly RuleChoice[] {
  return RULE_CHOICES.filter(({ presets }) => presets.includes(preset));
}

export function acceptedBy(rules: unknown, rule: string): readonly string[] {
  return textsOf(fieldOf(fieldOf(rules, rule), 'accept'));
}

function isAccepted(rules: unknown, { rule, covers }: RuleChoice, value: string): boolean {
  return acceptedBy(rules, rule).some(
    (accepted) => accepted === value || covers[accepted]?.includes(value) === true,
  );
}

export function rulesAcceptedByBoth(base: unknown, head: unknown): Record<string, unknown> {
  const settings = fieldsOf(base);
  const strict = RULE_CHOICES.filter(({ rule }) => Object.hasOwn(settings, rule)).map((choice) => {
    const listed = new Set([...acceptedBy(base, choice.rule), ...acceptedBy(head, choice.rule)]);
    const accept = [...listed].filter(
      (value) => isAccepted(base, choice, value) && isAccepted(head, choice, value),
    );
    return [choice.rule, { accept }] as const;
  });
  return { ...settings, ...Object.fromEntries(strict) };
}
