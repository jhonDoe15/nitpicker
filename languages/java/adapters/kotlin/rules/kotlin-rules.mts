import {
  COROUTINES,
  ONE_WAY_RULES,
  POTENTIAL_BUGS,
  STYLE,
} from '../scan/one-way/one-way-rules.mts';
import { appendSentence as untypedAppendSentence } from '../../../../../shared/messages/exception-sentence.mts';
export type RuleFinding = {
  readonly tool: string;
  readonly rule: string;
  readonly path?: string | undefined;
  readonly message: string;
  readonly classification: string;
  readonly allowedForm?: string | undefined;
  readonly [field: string]: unknown;
};

const appendSentence: (message: string, sentence: string | undefined) => string =
  untypedAppendSentence;

const DETEKT_TOOL = 'detekt';
const COMPILER_WARNINGS = new Map([
  ['DEPRECATION', 'kotlinc/deprecation'],
  ['TYPEALIAS_EXPANSION_DEPRECATION', 'kotlinc/deprecation'],
  ['UNCHECKED_CAST', 'kotlinc/unchecked'],
  ['USELESS_CAST', 'kotlinc/cast'],
]);
const BANNED_SUPPRESSIONS = [
  /^all$/i,
  /^detekt(?:[.:]|$)/i,
  /^ktlint(?:[.:]|$)/i,
  /^[A-Z][\dA-Z]*[a-z][\dA-Za-z]*$/,
];
const DETEKT_RULESETS = new Set([
  'comments',
  'complexity',
  COROUTINES,
  'empty-blocks',
  'exceptions',
  'formatting',
  'libraries',
  'naming',
  'performance',
  POTENTIAL_BUGS,
  'ruleauthors',
  STYLE,
]);

const RULESET_QUALIFIED = new RegExp(`^(?:${[...DETEKT_RULESETS].join('|')})[.:]`);

const UNUSED_CODE_TOKENS = new Set(['unused', 'UNUSED_PARAMETER', 'UNUSED_VARIABLE']);

export function isUnusedCodeSuppression(token: string): boolean {
  return UNUSED_CODE_TOKENS.has(token);
}

export const DISABLED_DETEKT_RULES = ['detekt.complexity.StringLiteralDuplication'];

export const SUPPRESSION_RULE = 'inline-suppression';

export const ONE_WAY_RULE_IDS = ONE_WAY_RULES.map(({ id }) => id);

export function isBannedSuppression(token: string): boolean {
  return (
    DETEKT_RULESETS.has(token) ||
    COMPILER_WARNINGS.has(token) ||
    RULESET_QUALIFIED.test(token) ||
    BANNED_SUPPRESSIONS.some((banned) => banned.test(token))
  );
}

export function compilerWarningRule(token: string): string | undefined {
  return COMPILER_WARNINGS.get(token);
}

export function withAllowedForm(finding: RuleFinding): RuleFinding {
  const rule = ONE_WAY_RULES.find(({ id }) => id === finding.rule);
  if (finding.tool !== DETEKT_TOOL || rule?.allowed === undefined) {
    return finding;
  }
  return {
    ...finding,
    message: appendSentence(finding.message, rule.allowed),
    allowedForm: rule.allowed,
  };
}
