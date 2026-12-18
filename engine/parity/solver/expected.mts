// Writes what the JavaScript solver answers for random questions, one JSON line each, for the engine's replay test
// (`cargo test solver::`, which reads `engine/tests/fixtures/solver/*.jsonl` and the files named in
// NITPICKER_SOLVER_CORPUS, separated by colons).
// Usage: node engine/parity/solver/expected.mts <profile> <seed> <count> <out.jsonl> [share of open answers kept]
// [explain]
// Profiles: whole, real, mixed, product, many, products (see questions.mts), bits (see vectors.mts).
// A line holds the conditions, the query and the options, and what the checks get: `table` (the truth table's
// verdict, null when it has too many rows), `linked` (needsValues), `z3` (decide) and, for default options,
// `final` (solveFacts without its cache). With `explain`, a line holds the counterexample (`z3`, `none` when there is
// none) instead, for `cargo test solver::model`.
import { appendFileSync, writeFileSync } from 'node:fs';
import { hasExactArithmetic, hasVectorOperations } from '../../../shared/logic/bitvectors/values.mts';
import { counterexample, decide } from '../../../shared/logic/decide.mts';
import { hasModels } from '../../../shared/logic/models/models.mts';
import { decideByTruthTable, needsValues } from '../../../shared/logic/propositional.mts';
import { questions, type Profile, type Question } from './questions.mts';
import { vectorQuestions } from './vectors.mts';

const [profile, seed, count, out, openShare = '1', mode] = process.argv.slice(2);
if (profile === undefined || seed === undefined || count === undefined || out === undefined) {
  throw new Error('usage: expected.mts <profile> <seed> <count> <out.jsonl> [share of open answers kept]');
}

async function answered({ conditions, query, options }: Question): Promise<Record<string, unknown>> {
  const table = decideByTruthTable(conditions, query) ?? null;
  const linked = needsValues(conditions, query);
  const terms = [...conditions, query];
  const numbers = hasModels(terms) || hasVectorOperations(terms) || hasExactArithmetic(terms);
  const z3 = await decide(conditions, query, options).catch(() => 'open');
  const settled = table !== null && table !== 'open';
  const asked = table === null || linked || numbers ? z3 : 'open';
  const final = Object.keys(options).length === 0 ? (settled ? table : asked) : undefined;
  return { conditions, query, options, table, linked, z3, final };
}

async function explained({ conditions, query, options }: Question): Promise<Record<string, unknown>> {
  const z3 = await counterexample(conditions, query, options).catch(() => 'none');
  return { conditions, query, options, explain: true, z3: z3 ?? 'none' };
}

const next = profile === 'bits' ? vectorQuestions(Number(seed)) : questions(profile as Profile, Number(seed));
let kept = 0;
let state = Number(seed) >>> 0;
writeFileSync(out, '');
while (kept < Number(count)) {
  const row = await (mode === 'explain' ? explained : answered)(next());
  state = (Math.imul(state, 1_664_525) + 1_013_904_223) >>> 0;
  if ((row['z3'] !== 'open' && row['z3'] !== 'none') || state / 4_294_967_296 < Number(openShare)) {
    appendFileSync(out, `${JSON.stringify(row, (key, value: unknown) => (key === 'range' ? undefined : value))}\n`);
    kept += 1;
  }
}
process.exit(0);
