import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { insideFolder } from '../../shared/paths/contained-path.mts';
import { parseArgs } from 'node:util';
import { fieldOf, listOf, parseJson, textOf } from '../../shared/values/readers.mts';
import type { Engine, Selection } from './calls.mts';
import { evidenceOf, evidenceText, keyed, type CaseRun, type Evidence } from './evaluate.mts';
import { judgementsOf, readProof, type Case, type Judgements, type Proof } from './manifest.mts';
import { instructions, observe } from './observe.mts';
import {
  checkout,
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

const USAGE =
  'usage: proof <run|check|pending|cost> <id or folder> [--engine <binary>] [--cache <dir>]';
const VERBS: readonly string[] = ['run', 'check', 'pending', 'cost'];
const CASE_FILE = 'case file';
const BASE_PREFIX = 'base/';
const PROVEN: Selection = 'proven';

function versions(one: Case): { readonly before: Version; readonly after: Version | undefined } {
  if (one.kind === 'seeded') {
    return { before: 'patched', after: 'commit' };
  }
  return { before: 'commit', after: one.kind === 'fix' ? 'fixed' : undefined };
}

function lineReader(found: Checkout): (file: string, line: number) => string {
  const lines = new Map<string, string[]>();
  function source(file: string): string {
    return file.startsWith(BASE_PREFIX) && found.base !== undefined
      ? insideFolder(found.base.dir, file.slice(BASE_PREFIX.length), CASE_FILE)
      : insideFolder(found.dir, file, CASE_FILE);
  }
  return function lineOf(file, line) {
    const text = lines.get(file) ?? readFileSync(source(file), 'utf8').split(/\r\n|\r|\n/u);
    lines.set(file, text);
    return text[line - 1] ?? '';
  };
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

function seen(session: Session, wanted: Wanted, selections: readonly Selection[]) {
  const { setup, proof } = session;
  return withCheckout(session, wanted, (found) => {
    const lineOf = lineReader(found);
    return selections.map((selection) => {
      const observed = observe(
        { engine: setup.engine, proof, found, processors: wanted.one.processors },
        selection,
      );
      return { findings: keyed(observed, lineOf), unread: observed.unread };
    });
  });
}

function caseRun(session: Session, one: Case): CaseRun {
  const { proof } = session;
  const { before, after } = versions(one);
  const selections: readonly Selection[] =
    one.kind === 'sample' || proof.fact ? [PROVEN] : [PROVEN, 'others'];
  const [own, others] = seen(session, { proof, one, version: before }, selections);
  const [later] =
    after === undefined ? [] : seen(session, { proof, one, version: after }, [PROVEN]);
  const unread = [own, others, later].flatMap((observed) => observed?.unread ?? []);
  return {
    one,
    before: own?.findings ?? [],
    after: later?.findings ?? [],
    others: others?.findings ?? [],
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

export function setupOf(
  root: string,
  engine: string | undefined,
  cache: string | undefined,
): Setup {
  const javaHome = process.env['JAVA_HOME'] || undefined;
  const binary =
    engine ||
    process.env['NITPICKER_ENGINE'] ||
    path.join(root, 'engine/target/release/nitpicker-engine');
  return {
    engine: {
      binary: path.resolve(binary),
      xpathRules: path.join(root, 'engine/tests/rules/all.json'),
      root,
      javac: javaHome === undefined ? 'javac' : path.join(javaHome, 'bin', 'javac'),
      valgrind: process.env['VALGRIND'] || 'valgrind',
      environment: process.env,
    },
    store: {
      cache: path.resolve(cache || path.join(homedir(), '.cache/nitpicker-rule-proof')),
      environment: process.env,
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

if (process.argv[1] === import.meta.filename) {
  process.exitCode = main(process.argv.slice(2), path.resolve(import.meta.dirname, '../..'));
}
