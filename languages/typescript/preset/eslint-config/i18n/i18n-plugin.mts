import type { Rule } from 'eslint';
import { ruleNamed } from '../typed/rule-views.mts';
import { type ReportFilter, withHint, withoutFixes, withReportFilter } from '../rule-hints.mts';
import { dropParseErrors, reportOncePerNode } from './i18n-filters.mts';
import { i18nRules } from './i18n-rules.mts';
import { policyPlugin } from '../registry/policy-plugins.mts';

const formatjs = policyPlugin('eslint-plugin-formatjs');

function withMessages(
  rule: Rule.RuleModule,
  messages: Readonly<Record<string, string>> = {},
): Rule.RuleModule {
  return { ...rule, meta: { ...rule.meta, messages: { ...rule.meta?.messages, ...messages } } };
}

type I18nRuleEntry = {
  readonly hint: string;
  readonly messages?: Readonly<Record<string, string>>;
  readonly filters?: readonly ReportFilter[];
  readonly ownsParseErrors?: unknown;
};

function i18nRule(name: string, { hint, messages, filters = [], ownsParseErrors }: I18nRuleEntry) {
  const filtered = [
    ...(ownsParseErrors === true ? [] : [dropParseErrors]),
    ...filters,
    reportOncePerNode,
  ].reduce(withReportFilter, withMessages(ruleNamed(formatjs.rules, name), messages));
  return withoutFixes(withHint(filtered, hint));
}

export const i18nPlugin = {
  rules: Object.fromEntries(
    Object.entries(i18nRules).map(([name, entry]) => [name, i18nRule(name, entry)]),
  ),
};
