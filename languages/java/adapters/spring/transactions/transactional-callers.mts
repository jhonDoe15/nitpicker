import path from 'node:path';
import { escapeRegExp } from '../../../../../shared/paths/glob.mts';
import {
  offsetOf,
  pathInside,
  readJavaSource,
  sourceFilesUnder,
} from '../../review-rules/java-sources.mts';
import { prefixOf } from './inherited-transactions.mts';
import { indexCalls } from './call-sites.mts';
import { bodyOf, delimiterStacks, nameAfter } from './bodies/method-bodies.mts';
import { reachedThroughProxy } from './proxy/proxied-methods.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import type {
  BodyKind,
  CallMatcher,
  CallSite,
  CallSource,
  CallState,
  DelimiterEntry,
  StepOutcome,
  SiteInput,
  TransactionOptions,
  TransactionRun,
} from './transaction-types.mts';

const BLOCK_BODY = 'block';
const LAMBDA_BODY = 'lambda';
const PROXIED_RULE = 'SpringDataWriteWithoutTransaction';
const RULES = new Set(['SpringMultiWriteWithoutTransaction', PROXIED_RULE]);
const TEST_SOURCES = /(?:^|[/\\])src[/\\]test[/\\]/u;
const TRANSACTIONAL_ARGUMENTS = /@(?:[\w.]*\.)?Transactional\b(\s*\((?:[^()]|\([^()]*\))*\))?/u;
const SPRING_OUTSIDE = /\bpropagation\s*=\s*[\w.]*\b(?:NOT_SUPPORTED|NEVER|SUPPORTS)\b/u;
const READ_ONLY = /\breadOnly\s*=\s*true\b/u;
const JAKARTA_OUTSIDE = /\b(?:NOT_SUPPORTED|NEVER|SUPPORTS)\b/u;
const JAKARTA = /\b(?:jakarta|javax)\.transaction\.Transactional\b/u;
const TRANSACTION_TYPES = 'TransactionTemplate|TransactionOperations|TransactionalOperator';
const DECLARED_TEMPLATES = new RegExp(
  String.raw`\b(?:${TRANSACTION_TYPES})(?:\s*<[\w<>?, ]*>)?\s+(\w+)|(\w+)\s*:\s*(?:${TRANSACTION_TYPES})\b`,
  'gu',
);
const CONTROL = new Set([
  'if',
  'for',
  'while',
  'switch',
  'catch',
  'synchronized',
  'try',
  'with',
  'when',
]);
const CONTROL_HEADER = /^(?:else|try|finally|do|static|when|(?:case|default)\b.*)?$/u;
const TYPE_KEYWORD = /\b(?:class|interface|object|enum|record)\s+\w+/u;
const WRAPPER_LOOKBEHIND = 80;

function beforeIndex(text: string, index: number, length: number): string {
  return text.slice(Math.max(0, index - length), index);
}

function declaresJava(callee: string | undefined, kotlin: boolean): boolean {
  return callee !== undefined && !CONTROL.has(callee) && !kotlin;
}

function codeKind(trimmed: string, kotlin: boolean): BodyKind {
  const callee = /([\w$]+)\s*\([^]*\)\s*(?:throws[^]*)?$/u.exec(trimmed)?.[1];
  const control = CONTROL.has(String(callee));
  if (/\bfun\b/u.test(trimmed) || declaresJava(callee, kotlin)) {
    return 'method';
  }
  return control || CONTROL_HEADER.test(trimmed) || !kotlin ? BLOCK_BODY : LAMBDA_BODY;
}

function kindOf(header: string, kotlin: boolean): BodyKind {
  const trimmed = header.trim();
  if (
    /\bnew\s/u.test(trimmed) ||
    (trimmed.includes('->') && !/^(?:case|default)\b/u.test(trimmed))
  ) {
    return LAMBDA_BODY;
  }
  if (TYPE_KEYWORD.test(trimmed) && !/\bfun\b/u.test(trimmed)) {
    return 'class';
  }
  return codeKind(trimmed, kotlin);
}

function runsIn(header: string, text: string): StepOutcome {
  const annotation = TRANSACTIONAL_ARGUMENTS.exec(header);
  if (annotation === null) {
    return undefined;
  }
  const jakarta = JAKARTA.test(annotation[0]) || JAKARTA.test(text);
  return !(jakarta ? JAKARTA_OUTSIDE : SPRING_OUTSIDE).test(annotation[1] ?? '');
}

function templateCall(text: string): CallMatcher {
  const names = [...text.matchAll(DECLARED_TEMPLATES)].map((match) => String(match[1] ?? match[2]));
  if (names.length === 0) {
    return { test: () => false };
  }
  const receivers = names.map((name) => escapeRegExp(name)).join('|');
  return new RegExp(
    String.raw`\b(?:${receivers})\s*\.\s*(?:execute|executeWithoutResult|transactional)\s*$`,
    'u',
  );
}

function parenStep(state: CallState, entry: DelimiterEntry): StepOutcome {
  if (state.call.test(beforeIndex(state.text, entry.index, WRAPPER_LOOKBEHIND))) {
    return !state.crossed;
  }
  state.crossed ||= state.text.slice(entry.index, state.offset).includes('->');
  return undefined;
}

function isCallback(
  state: CallState,
  header: string,
  wrapped: DelimiterEntry | undefined,
): boolean {
  if (state.call.test(header.trimEnd())) {
    return true;
  }
  return (
    wrapped !== undefined &&
    state.call.test(beforeIndex(state.text, wrapped.index, WRAPPER_LOOKBEHIND))
  );
}

function classStep(state: CallState, header: string): boolean {
  if (state.method === undefined || state.crossed) {
    return false;
  }
  const own = runsIn(state.method, state.text);
  const runs = own ?? runsIn(header, state.text) ?? false;
  return runs && state.proxied(state.method, own === undefined ? header : state.method);
}

function braceStep(
  state: CallState,
  entry: DelimiterEntry,
  wrapped: DelimiterEntry | undefined,
): StepOutcome {
  const header = prefixOf(state.text, entry.index);
  const kind = kindOf(header, state.kotlin);
  if (kind === 'class') {
    return classStep(state, header);
  }
  if (kind === 'method' && state.method === undefined) {
    state.method = header;
  }
  if (kind !== LAMBDA_BODY && kind !== BLOCK_BODY) {
    return undefined;
  }
  if (kind === LAMBDA_BODY && isCallback(state, header, wrapped)) {
    return !state.crossed;
  }
  state.crossed ||= kind === LAMBDA_BODY;
  return undefined;
}

function siteTransactional(input: SiteInput): boolean {
  const { text, stack, offset, reference, call, kotlin, proxied } = input;
  const unread = { crossed: reference, method: undefined };
  const state: CallState = { text, offset, call, kotlin, proxied, ...unread };
  const outward = stack.toReversed();
  for (const [position, entry] of outward.entries()) {
    const next = outward[position + 1];
    const wrapped = next?.character === '(' ? next : undefined;
    const decided =
      entry.character === '(' ? parenStep(state, entry) : braceStep(state, entry, wrapped);
    if (decided !== undefined) {
      return decided;
    }
  }
  return false;
}

function sourcesOf(projectRoot: string, roots: readonly string[]): CallSource[] {
  return [...new Set(roots)]
    .flatMap((root) => sourceFilesUnder(pathInside(projectRoot, root), ['.java', '.kt']))
    .filter((file) => !TEST_SOURCES.test(file))
    .map((file) => ({ file: path.resolve(file), text: String(readJavaSource(file)) }));
}

function createRun({ projectRoot, roots }: TransactionOptions): TransactionRun {
  const sources = sourcesOf(projectRoot, roots);
  const texts = new Map(sources.map(({ file, text }) => [file, text]));
  const calls = indexCalls(sources);
  const stacks = new Map<string, Map<number, DelimiterEntry[]>>();
  const templates = new Map<string, CallMatcher>();
  function textOf(file: string): string {
    const known = texts.get(file);
    if (known !== undefined) {
      return known;
    }
    const text = String(readJavaSource(file));
    texts.set(file, text);
    return text;
  }
  function stackAt(file: string, offset: number): readonly DelimiterEntry[] {
    let known = stacks.get(file);
    if (known === undefined) {
      const sites = [...calls.values()].flat().filter((site) => site.file === file);
      known = delimiterStacks(
        textOf(file),
        sites.map((site) => site.offset),
      );
      stacks.set(file, known);
    }
    return known.get(offset) ?? [];
  }
  function templateOf(file: string): CallMatcher {
    let known = templates.get(file);
    if (known === undefined) {
      known = templateCall(textOf(file));
      templates.set(file, known);
    }
    return known;
  }
  return { calls, textOf, stackAt, templateOf };
}

type Walk = { readonly proxy: boolean; readonly firstVisit: (method: string) => boolean };

function firstVisits(): Walk['firstVisit'] {
  const seen = new Set<string>();
  return (method) => {
    const first = !seen.has(method);
    seen.add(method);
    return first;
  };
}

function transactionalAt(site: CallSite, run: TransactionRun, walk: Walk): boolean {
  const { proxy, firstVisit } = walk;
  const { file, offset, reference } = site;
  const kotlin = file.endsWith('.kt');
  const calls = {
    sitesOf: (name: string) => run.calls.get(name) ?? [],
    textOf: run.textOf,
    transactional: (inner: CallSite) => transactionalAt(inner, run, walk),
    firstVisit,
  };
  return siteTransactional({
    text: run.textOf(file),
    stack: run.stackAt(file, offset),
    offset,
    reference,
    call: run.templateOf(file),
    kotlin,
    proxied: (header, annotated) =>
      !proxy ||
      (!READ_ONLY.test(annotated) && reachedThroughProxy({ header, file, kotlin }, calls)),
  });
}

function runsInTransactions(
  finding: JavaFinding,
  run: TransactionRun,
  projectRoot: string,
): boolean {
  const file = path.resolve(projectRoot, finding.path);
  const text = run.textOf(file);
  const method = nameAfter(text, offsetOf(text, { line: finding.location?.line ?? 1 }));
  if (method === undefined) {
    return false;
  }
  const body = bodyOf(text, method.open);
  const sites = (run.calls.get(method.name) ?? []).filter(
    (site) => site.file !== file || site.offset < body.begin || site.offset > body.end,
  );
  const proxy = finding.rule === PROXIED_RULE;
  return (
    sites.length > 0 &&
    sites.every((site) => transactionalAt(site, run, { proxy, firstVisit: firstVisits() }))
  );
}

export function withoutTransactionalCallers<T extends JavaFinding>(
  findings: T[],
  { projectRoot, roots }: TransactionOptions,
): T[] {
  const candidates = findings.filter(({ tool, rule }) => tool === 'pmd' && RULES.has(rule));
  if (candidates.length === 0) {
    return findings;
  }
  const run = createRun({ projectRoot, roots });
  const checked = new Set(candidates);
  return findings.filter(
    (finding) => !(checked.has(finding) && runsInTransactions(finding, run, projectRoot)),
  );
}
