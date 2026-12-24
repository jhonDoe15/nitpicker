import {
  JVM_REGEX_RULES,
  jvmPatternFlags,
} from '../../../../../../shared/rules/regex/jvm-patterns.mts';
import {
  REGEX_DIALECTS,
  patternDefects,
} from '../../../../../../core/tooling/regex-patterns/pattern-defects.mts';
import { literalText, regexSites } from './regex-values.mts';
import type { RegexSite } from './regex-values.mts';
import type { Scanned, Subjected } from '../typed/scan-shapes.mts';
import { callUntyped } from '../../../../../../shared/values/boundaries/untyped-call.mts';
import { fieldOf, listOf, textOf } from '../../../../../../shared/values/readers.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

const RULE_OF_KIND: Readonly<Record<string, string>> = JVM_REGEX_RULES;

const REGEX_DEFECT_MESSAGES = {
  [JVM_REGEX_RULES.part]:
    'A part of this regex never changes what it matches, does not do what it looks like, or has a shorter form with the same meaning: remove it, or rewrite it to match what was meant.',
  [JVM_REGEX_RULES.backtracking]:
    'This regex backtracks super-linearly on some inputs: rewrite it without nested or overlapping quantifiers, or use a string function. An exception fits only when the input is bounded and trusted.',
};

function siteDefects(scanned: Scanned, site: RegexSite): (Subjected & { message: string })[] {
  const pattern = literalText(scanned, site.part);
  const flags = jvmPatternFlags(
    site.options.map(({ start, end }) => scanned.code.slice(start, end)),
  );
  if (pattern === undefined || flags === undefined) {
    return [];
  }
  const found = callUntyped(patternDefects, pattern, { flags, dialect: REGEX_DIALECTS.java });
  return listOf(fieldOf(found, 'defects')).map((defect) => ({
    rule: present(RULE_OF_KIND[textOf(fieldOf(defect, 'kind'))]),
    offset: site.start,
    subject: `${textOf(fieldOf(defect, 'rule'))} ${pattern}`,
    message: textOf(fieldOf(defect, 'message')),
  }));
}

export function regexDefects(scanned: Scanned): (Subjected & { message: string })[] {
  return regexSites(scanned).flatMap((site) => siteDefects(scanned, site));
}

export const kotlinSourceRules = {
  messages: REGEX_DEFECT_MESSAGES,
  main: [regexDefects],
};
