import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { fieldOf, listOf, parseJson, textOf } from '../../shared/values/readers.mts';
import {
  evidenceOf,
  evidenceText,
  keyed,
  type CaseRun,
  type Evidence,
  type Keyed,
} from './evaluate.mts';
import { judgementsOf, readProof, type Case, type Judgements, type Proof } from './manifest.mts';
import { instructions, observe, type Engine, type Selection } from './observe.mts';
import { checkout, remove, type Version } from './sources.mts';

export type Setup = {
  readonly engine: Engine;
  readonly cache: string;
  readonly print: (text: string) => void;
};

const USAGE =
  'usage: proof <run|check|pending|cost> <id or folder> [--engine <binary>] [--cache <dir>]';

function versions(one: Case): { readonly before: Version; readonly after: Version | undefined } {
  if (one.kind === 'seeded') {
    return { before: 'patched', after: 'commit' };
  }
  return { before: 'commit', after: one.kind === 'fix' ? 'fixed' : undefined };
}

function seen(
  setup: Setup,
  proof: Proof,
  one: Case,
  version: Version,
  selections: readonly Selection[],
) {
  const found = checkout(proof, one, version, setup.cache);
  try {
    const lines = new Map<string, string[]>();
    const lineOf = (file: string, line: number): string => {
      const source =
        file.startsWith('base/') && found.base !== undefined
          ? path.join(found.base.dir, file.slice('base/'.length))
          : path.join(found.dir, file);
      const text = lines.get(file) ?? readFileSync(source, 'utf8').split('\n');
      lines.set(file, text);
      return text[line - 1] ?? '';
    };
    return selections.map((selection) => {
      const observed = observe(setup.engine, proof, found, selection);
      return { findings: keyed(observed, lineOf), unread: observed.unread };
    });
  } finally {
    remove(found);
  }
}

function caseRun(setup: Setup, proof: Proof, one: Case): CaseRun {
  const { before, after } = versions(one);
  const selections: readonly Selection[] =
    one.kind === 'sample' ? ['proven'] : ['proven', 'others'];
  const [own, others] = seen(setup, proof, one, before, selections);
  const [later] = after === undefined ? [] : seen(setup, proof, one, after, ['proven']);
  const found: readonly Keyed[] = own?.findings ?? [];
  return {
    one,
    before: found,
    after: later?.findings ?? [],
    others: others?.findings ?? [],
    unread: [
      ...new Set([own, others, later].flatMap((observed) => observed?.unread ?? [])),
    ].toSorted(),
  };
}

function judgementsIn(folder: string): Judgements {
  const file = path.join(folder, 'judgements.json');
  return existsSync(file) ? judgementsOf(readFileSync(file, 'utf8')) : {};
}

function prove(setup: Setup, proof: Proof): Evidence {
  const runs = proof.cases.map((one) => caseRun(setup, proof, one));
  return evidenceOf(proof, runs, judgementsIn(proof.folder));
}

function summary(evidence: Evidence): string {
  const { true: right, false: wrong, debatable, unjudged } = evidence.counts;
  const problems = evidence.cases.filter((one) => one.caught !== undefined);
  const count = (keep: (one: (typeof problems)[number]) => boolean | undefined): number =>
    problems.filter(keep).length;
  return [
    `${evidence.id}: ${evidence.status} (compared with ${evidence.comparedWith})`,
    `  problems: ${String(count((one) => one.caught))} of ${String(problems.length)} reported, ` +
      `${String(count((one) => one.newVsToday))} not found today`,
    `  findings: ${String(right)} true, ${String(wrong)} false, ${String(debatable)} debatable, ` +
      `${String(unjudged)} not judged`,
    ...evidence.reasons.map((reason) => `  - ${reason}`),
    '',
  ].join('\n');
}

function changes(previous: string, evidence: Evidence): string[] {
  const before = new Map(
    listOf(fieldOf(parseJson(previous), 'cases')).map((one) => [textOf(fieldOf(one, 'name')), one]),
  );
  return evidence.cases.flatMap((one) => {
    const then = listOf(fieldOf(before.get(one.name), 'findings'));
    const known = new Set(then.map((finding) => textOf(fieldOf(finding, 'key'))));
    const now = new Set(one.findings.map((finding) => finding.key));
    const added = one.findings
      .filter((finding) => !known.has(finding.key))
      .map(
        (finding) =>
          `${one.name}: new ${finding.key} ${finding.rule} ${finding.file}:${String(finding.line)}`,
      );
    const gone = then
      .filter((finding) => !now.has(textOf(fieldOf(finding, 'key'))))
      .map(
        (finding) =>
          `${one.name}: gone ${textOf(fieldOf(finding, 'key'))} ${textOf(fieldOf(finding, 'file'))}`,
      );
    return [...added, ...gone];
  });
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
        .map(
          ({ found, wanted }) =>
            `${found.key} [${wanted}] ${one.name} ${found.file}:${String(found.line)} ${found.rule}: ${found.message}`,
        ),
    )
    .join('\n');
}

function cost(setup: Setup, proof: Proof): string {
  return proof.cases
    .map((one) => {
      const found = checkout(proof, one, versions(one).before, setup.cache);
      try {
        const count = instructions(setup.engine, proof, found);
        return `${one.name}: ${String(count)} instructions on ${String(found.files.length)} files`;
      } finally {
        remove(found);
      }
    })
    .join('\n');
}

export function runProof(setup: Setup, verb: string, folder: string): number {
  const proof = readProof(folder);
  if (verb === 'cost') {
    setup.print(`${cost(setup, proof)}\n`);
    return 0;
  }
  const evidence = prove(setup, proof);
  const file = path.join(folder, 'evidence.json');
  if (verb === 'pending') {
    setup.print(`${pending(evidence)}\n`);
    return 0;
  }
  setup.print(summary(evidence));
  if (verb === 'run') {
    writeFileSync(file, evidenceText(evidence));
    return 0;
  }
  const previous = existsSync(file) ? readFileSync(file, 'utf8') : '';
  if (previous === evidenceText(evidence)) {
    return 0;
  }
  const differences = previous === '' ? ['there is no evidence.json'] : changes(previous, evidence);
  setup.print(`evidence.json differs from this run\n${differences.join('\n')}\n`);
  return 1;
}

export function main(args: readonly string[], root: string): number {
  const { values, positionals } = parseArgs({
    args: [...args],
    allowPositionals: true,
    options: { engine: { type: 'string' }, cache: { type: 'string' } },
  });
  const [verb, target] = positionals;
  if (
    verb === undefined ||
    target === undefined ||
    !['run', 'check', 'pending', 'cost'].includes(verb)
  ) {
    process.stderr.write(`${USAGE}\n`);
    return 2;
  }
  const binary =
    values.engine ??
    process.env['NITPICKER_ENGINE'] ??
    path.join(root, 'engine/target/release/nitpicker-engine');
  const setup: Setup = {
    engine: {
      binary: path.resolve(binary),
      xpathRules: path.join(root, 'engine/tests/rules/all.json'),
      root,
    },
    cache: path.resolve(values.cache ?? path.join(homedir(), '.cache/nitpicker-rule-proof')),
    print: (text) => process.stdout.write(text),
  };
  const folder = existsSync(path.join(target, 'proof.json'))
    ? target
    : path.join(root, 'evals/rule-proof', target);
  return runProof(setup, verb, path.resolve(folder));
}

if (process.argv[1] === import.meta.filename) {
  process.exitCode = main(process.argv.slice(2), path.resolve(import.meta.dirname, '../..'));
}
