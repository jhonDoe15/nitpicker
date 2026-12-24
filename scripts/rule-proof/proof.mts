import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { detachLocalGitVariables } from '../../core/diff/git/environment/local-variables.mts';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';
import { insideFolder } from '../../shared/paths/contained-path.mts';
import { parseArgs } from 'node:util';
import { fieldOf, listOf, parseJson, textOf } from '../../shared/values/readers.mts';
import { nativeCompilerPath } from '../../languages/typescript/adapters/typed-engine/compiler-binary.mts';
import type { Engine, Selection } from './calls.mts';
import { gateOthers } from './gate/gate.mts';
import { evidenceOf, evidenceText, keyed, type CaseRun, type Evidence } from './evaluate.mts';
import { judgementsOf, readProof, type Case, type Judgements, type Proof } from './manifest.mts';
import { instructions, observe } from './observe.mts';
import {
  checkout,
  lineReader,
  remove,
  type Checkout,
  type Store,
  type Version,
  type Wanted,
} from './sources.mts';

export type Setup = {
  readonly engine: Engine;
  readonly store: Store;
  readonly print: (text: string) => void;
};

type Session = { readonly setup: Setup; readonly proof: Proof };
type CaseVersion = { readonly one: Case; readonly version: Version };
type Seen = { readonly findings: CaseRun['before']; readonly unread: readonly string[] };

const USAGE =
  'usage: proof <run|check|pending|cost> <id or folder> [--engine <binary>] [--cache <dir>]';
const VERBS: readonly string[] = ['run', 'check', 'pending', 'cost'];
const CASE_FILE = 'case file';
const PROVEN: Selection = 'proven';
const NOTHING: Seen = { findings: [], unread: [] };

function versions(one: Case): { readonly before: Version; readonly after: Version | undefined } {
  if (one.kind === 'seeded') {
    return { before: 'patched', after: 'commit' };
  }
  return { before: 'commit', after: one.kind === 'fix' ? 'fixed' : undefined };
}

function withCheckout<Result>(
  { setup }: Session,
  wanted: Wanted,
  use: (found: Checkout) => Result,
): Result {
  const found = checkout(setup.store, wanted);
  try {
    return use(found);
  } finally {
    remove(found);
  }
}

function withObserver<Result>(
  session: Session,
  wanted: Wanted,
  use: (observed: (selection: Selection) => Seen) => Result,
): Result {
  const { setup, proof } = session;
  return withCheckout(session, wanted, (found) => {
    const lineOf = lineReader(found);
    const { processors, at } = wanted.one;
    return use((selection) => {
      const observed = observe(
        { engine: setup.engine, proof, found, processors },
        selection,
        at.map(({ file }) => file),
      );
      return { findings: keyed(observed, lineOf), unread: observed.unread };
    });
  });
}

function firstRun(session: Session, one: Case, version: Version): { own: Seen; others: Seen } {
  const compared = one.kind !== 'sample' && !session.proof.fact;
  return withObserver(session, { proof: session.proof, one, version }, (observed) => ({
    own: observed(PROVEN),
    others: compared ? observed('others') : NOTHING,
  }));
}

function laterRun(session: Session, one: Case, version: Version | undefined): Seen {
  return version === undefined
    ? NOTHING
    : withObserver(session, { proof: session.proof, one, version }, (observed) => observed(PROVEN));
}

function gateRun({ setup, proof }: Session, { one, version }: CaseVersion, known: Seen): Seen {
  if (one.kind === 'sample' || proof.gate.length === 0) {
    return NOTHING;
  }
  const { others, unread } = gateOthers({ ...setup, proof, one, version }, known.findings);
  return { findings: others, unread };
}

function caseRun(session: Session, one: Case): CaseRun {
  const { before, after } = versions(one);
  const { own, others } = firstRun(session, one, before);
  const later = laterRun(session, one, after);
  const gate = gateRun(session, { one, version: before }, others);
  const unread = [own, others, later, gate].flatMap((observed) => observed.unread);
  return {
    one,
    before: own.findings,
    after: later.findings,
    others: [...others.findings, ...gate.findings],
    unread: [...new Set(unread)].toSorted(),
  };
}

function textIn(folder: string, name: string): string | undefined {
  const file = insideFolder(folder, name, CASE_FILE);
  return existsSync(file) ? readFileSync(file, 'utf8') : undefined;
}

function prove(session: Session): Evidence {
  const { proof } = session;
  const runs = proof.cases.map((one) => caseRun(session, one));
  const text = textIn(proof.folder, 'judgements.json');
  const judgements: Judgements = text === undefined ? {} : judgementsOf(text);
  return evidenceOf(proof, runs, judgements);
}

function summary(evidence: Evidence): string {
  const { true: right, false: wrong, debatable, unjudged } = evidence.counts;
  const problems = evidence.cases.filter((one) => one.caught !== 'not-asked');
  const caught = problems.filter((one) => one.caught === 'yes').length;
  const unseen = problems.filter((one) => one.newVsToday === 'yes').length;
  return [
    `${evidence.id}: ${evidence.status} (compared with ${evidence.comparedWith})`,
    `  problems: ${String(caught)} of ${String(problems.length)} reported, ${String(unseen)} not found today`,
    `  findings: ${String(right)} true, ${String(wrong)} false, ${String(debatable)} debatable, ` +
      `${String(unjudged)} not judged`,
    ...evidence.reasons.map((reason) => `  - ${reason}`),
    '',
  ].join('\n');
}

function changesIn(
  name: string,
  then: readonly unknown[],
  now: Evidence['cases'][number]['findings'],
): string[] {
  const known = new Set(then.map((finding) => textOf(fieldOf(finding, 'key'))));
  const current = new Set(now.map((finding) => finding.key));
  const added = now
    .filter((finding) => !known.has(finding.key))
    .map(
      (finding) =>
        `${name}: new ${finding.key} ${finding.rule} ${finding.file}:${String(finding.line)}`,
    );
  const gone = then
    .filter((finding) => !current.has(textOf(fieldOf(finding, 'key'))))
    .map(
      (finding) =>
        `${name}: gone ${textOf(fieldOf(finding, 'key'))} ${textOf(fieldOf(finding, 'file'))}`,
    );
  return [...added, ...gone];
}

function changes(previous: string, evidence: Evidence): string[] {
  const before = new Map(
    listOf(fieldOf(parseJson(previous), 'cases')).map((one) => [textOf(fieldOf(one, 'name')), one]),
  );
  return evidence.cases.flatMap((one) =>
    changesIn(one.name, listOf(fieldOf(before.get(one.name), 'findings')), one.findings),
  );
}

function pending(evidence: Evidence): string {
  return evidence.cases
    .flatMap((one) =>
      [
        ...[...one.findings, ...one.after].map((found) => ({
          found,
          wanted: 'true|false|debatable',
        })),
        ...one.today.map((found) => ({ found, wanted: 'same|unrelated' })),
      ]
        .filter(({ found }) => found.verdict === 'unjudged')
        .map(({ found, wanted }) => {
          const place = `${found.file}:${String(found.line)}`;
          return `${found.key} [${wanted}] ${one.name} ${place} ${found.rule}: ${found.message}`;
        }),
    )
    .join('\n');
}

function cost(session: Session): string {
  const { setup, proof } = session;
  return proof.cases
    .map((one) =>
      withCheckout(session, { proof, one, version: versions(one).before }, (found) => {
        const count = instructions({
          engine: setup.engine,
          proof,
          found,
          processors: one.processors,
        });
        return `${one.name}: ${String(count)} instructions on ${String(found.files.length)} files`;
      }),
    )
    .join('\n');
}

function checked(setup: Setup, evidence: Evidence, previous: string | undefined): number {
  if (previous === evidenceText(evidence)) {
    return 0;
  }
  const differences =
    previous === undefined ? ['there is no evidence.json'] : changes(previous, evidence);
  setup.print(`evidence.json differs from this run\n${differences.join('\n')}\n`);
  return 1;
}

export function runProof(setup: Setup, verb: string, folder: string): number {
  const session: Session = { setup, proof: readProof(folder) };
  if (verb === 'cost') {
    setup.print(`${cost(session)}\n`);
    return 0;
  }
  const evidence = prove(session);
  if (verb === 'pending') {
    setup.print(`${pending(evidence)}\n`);
    return 0;
  }
  setup.print(summary(evidence));
  if (verb === 'run') {
    writeFileSync(insideFolder(folder, 'evidence.json', CASE_FILE), evidenceText(evidence));
    return 0;
  }
  return checked(setup, evidence, textIn(folder, 'evidence.json'));
}

function engineOf(
  root: string,
  chosen: string | undefined,
  environment: NodeJS.ProcessEnv,
): Setup['engine'] {
  const built = path.join(root, 'engine/target/release/nitpicker-engine');
  return {
    binary: path.resolve(chosen ?? (environment['NITPICKER_ENGINE'] || built)),
    xpathRules: path.join(root, 'engine/tests/rules/all.json'),
    root,
    gate: path.join(root, 'core/cli.mts'),
    javac: path.join(environment['JAVA_HOME'] ? `${environment['JAVA_HOME']}/bin` : '', 'javac'),
    valgrind: environment['VALGRIND'] || 'valgrind',
    compiler: nativeCompilerPath(),
    environment,
  };
}

export function setupOf(
  root: string,
  engine: string | undefined,
  cache: string | undefined,
): Setup {
  const environment = { ...process.env };
  detachLocalGitVariables(environment);
  return {
    engine: engineOf(root, engine, environment),
    store: {
      cache: path.resolve(cache || path.join(homedir(), '.cache/nitpicker-rule-proof')),
      environment,
    },
    print: (text) => process.stdout.write(text),
  };
}

export function main(args: readonly string[], root: string): number {
  const { values, positionals } = parseArgs({
    args: [...args],
    allowPositionals: true,
    options: { engine: { type: 'string' }, cache: { type: 'string' } },
  });
  const [verb, target] = positionals;
  if (verb === undefined || target === undefined || !VERBS.includes(verb)) {
    process.stderr.write(`${USAGE}\n`);
    return 2;
  }
  const local = existsSync(path.resolve(target, 'proof.json'));
  const folder = local
    ? path.resolve(target)
    : insideFolder(path.resolve(root, 'evals/rule-proof'), target, CASE_FILE);
  return runProof(setupOf(root, values.engine, values.cache), verb, folder);
}

whenInvoked(import.meta.url, (args) => {
  process.exitCode = main(args, path.resolve(import.meta.dirname, '../..'));
});
