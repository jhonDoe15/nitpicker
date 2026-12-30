import { describe, expect, it } from 'vitest';
import { FUNCTION_EXCEPTION_RULES, NAME_EXCEPTION_RULES } from '../../policy.mts';
import {
  appendSentence,
  escapeGlob,
  hasExceptionRoute,
} from '../../messages/exception-sentence.mts';
import { exceptionHint, exceptionMatcher } from '../../rules/exceptions.mts';
import { applyFindingExceptions, type ExceptionEntry } from '../finding-exceptions.mts';
import { clonePartnerPath, functionNameOf, type MatchedFinding } from '../matching.mts';
import { sharedRouteRule } from '../routes.mts';
import { canonicalRule, exceptionRoute, normalizeFunctionName } from '../rule-names.mts';
import { CODING_STANDARDS_RULE_PREFIXES, RULES_WITH_TOOLS, toolsOf } from '../rule-tools.mts';
import { EXCEPTION_KEYS } from '../validation.mts';
import cases from './exception-cases.json' with { type: 'json' };
import ruleToolsFile from './rule-tools.json' with { type: 'json' };

type Route = {
  readonly rule: string;
  readonly path: string;
  readonly function?: string;
  readonly name?: string;
};
type Cases = {
  readonly keys: readonly string[];
  readonly functionNames: Readonly<Record<string, string>>;
  readonly globs: Readonly<Record<string, string>>;
  readonly routes: readonly { readonly entry: Route; readonly sentence: string }[];
  readonly appended: readonly {
    readonly message: string;
    readonly text: string;
    readonly routed: boolean;
  }[];
  readonly partners: readonly {
    readonly finding: MatchedFinding;
    readonly partner: string | null;
  }[];
  readonly subjects: readonly {
    readonly tool: string;
    readonly symbol: string;
    readonly name: string | null;
  }[];
  readonly canonical: Readonly<Record<string, string>>;
  readonly excepted: readonly {
    readonly entries: readonly ExceptionEntry[];
    readonly rule: string;
    readonly paths: readonly string[];
    readonly isExcepted: boolean;
  }[];
  readonly accepted: readonly {
    readonly entry: ExceptionEntry;
    readonly accepts: readonly MatchedFinding[];
    readonly leaves: readonly MatchedFinding[];
  }[];
};

const CASES: Cases = cases;
const BARE_ROUTES = CASES.routes.filter(
  ({ entry }) => entry.function === undefined && entry.name === undefined,
);

function narrowed(rule: string): { narrowed?: string } {
  if (FUNCTION_EXCEPTION_RULES.includes(rule)) {
    return { narrowed: 'function' };
  }
  return NAME_EXCEPTION_RULES.includes(rule) ? { narrowed: 'name' } : {};
}

function described(rule: string): [string, unknown] {
  const tools = toolsOf(rule) ?? [];
  const isOffered = tools.some((tool) => sharedRouteRule({ tool, rule }) === rule);
  return [rule, { tools, ...(isOffered ? { offered: true, ...narrowed(rule) } : {}) }];
}

function ruleTools(): unknown {
  return {
    rules: Object.fromEntries(RULES_WITH_TOOLS.toSorted().map(described)),
    prefixes: Object.fromEntries(CODING_STANDARDS_RULE_PREFIXES.map(described)),
  };
}

describe('the exceptions that the engine reads too', () => {
  it('names the tools of every rule and what its findings offer', () => {
    expect(ruleToolsFile).toEqual(ruleTools());
  });

  it('knows every key of an entry', () => {
    expect(CASES.keys).toEqual(EXCEPTION_KEYS);
  });

  it('compares function names without their parameters', () => {
    const names = Object.keys(CASES.functionNames);

    expect(Object.fromEntries(names.map((name) => [name, normalizeFunctionName(name)]))).toEqual(
      CASES.functionNames,
    );
  });

  it('writes a path as a glob', () => {
    const paths = Object.keys(CASES.globs);

    expect(Object.fromEntries(paths.map((path) => [path, escapeGlob(path)]))).toEqual(CASES.globs);
  });

  it.each(CASES.routes)('words the entry for $entry.rule', ({ entry, sentence }) => {
    expect(exceptionRoute(entry)).toBe(sentence);
  });

  it.each(BARE_ROUTES)('words the hint for $entry.rule', ({ entry, sentence }) => {
    expect(exceptionHint(entry.rule, entry.path)).toBe(sentence);
  });

  it.each(CASES.appended)('appends to $message', ({ message, text, routed }) => {
    expect(appendSentence(message, 'Next.')).toBe(text);
    expect(hasExceptionRoute(message)).toBe(routed);
  });

  it.each(CASES.partners)('reads the clone $finding.identity', ({ finding, partner }) => {
    expect(clonePartnerPath(finding) ?? null).toBe(partner);
  });

  it.each(CASES.subjects)('names the function of $symbol from $tool', (subject) => {
    expect(functionNameOf(subject) ?? null).toBe(subject.name);
  });

  it('drops the tool before a rule', () => {
    const rules = Object.keys(CASES.canonical);

    expect(Object.fromEntries(rules.map((rule) => [rule, canonicalRule(rule)]))).toEqual(
      CASES.canonical,
    );
  });

  it.each(CASES.excepted)('excepts $rule in $paths', ({ entries, rule, paths, isExcepted }) => {
    expect(exceptionMatcher(entries)(rule, ...paths)).toBe(isExcepted);
  });

  it.each(CASES.accepted)('accepts what $entry names', ({ entry, accepts, leaves }) => {
    expect(applyFindingExceptions([...accepts, ...leaves], [entry])).toEqual(leaves);
  });
});
