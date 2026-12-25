// Checks the engine's counterexamples with the JavaScript solver: each shown value is pinned on its unknown, and
// the conditions with the query denied must still be satisfiable. A value shown as NaN pins its not-a-number flag, and
// a shown number denies the flag unless its truth is shown as true. Unshown unknowns stay free.
// Usage: NITPICKER_SOLVER_MODELS=<out.jsonl> NITPICKER_SOLVER_CORPUS=<rows.jsonl> cargo test solver::model, then
// node engine/parity/solver/models.mts <out.jsonl>
import { readFileSync } from 'node:fs';
import { encoded } from '../../../shared/logic/decide.mts';
import type { Z3Bool, Z3Expression } from '../../../shared/logic/typed/solver-types.mts';
import type { Term } from '../../../shared/logic/typed/term-types.mts';

type Checked = {
  readonly conditions: Term[];
  readonly query: Term;
  readonly options: Record<string, boolean>;
  readonly engine: string;
};

const FRACTION = /^\(\/ (?<top>\d+)\.0 (?<bottom>\d+)\.0\)$/u;
const NOT_A_NUMBER = 'not-a-number:';
const NEGATED = /^\(- (?<inner>.+)\)$/u;

function rational(text: string): string {
  const inner = NEGATED.exec(text)?.groups?.['inner'];
  if (inner !== undefined) {
    return `-${rational(inner)}`;
  }
  const fraction = FRACTION.exec(text)?.groups;
  return fraction === undefined ? text.replace(/\.0$/u, '') : `${fraction['top']}/${fraction['bottom']}`;
}

function shownValues(text: string, label: string): string[] {
  const found: string[] = [];
  for (const part of text.split(', ')) {
    if (part.startsWith(`${label} = `)) {
      found.push(part.slice(label.length + 3));
    }
  }
  return found;
}

function flagPins(not: (flag: Z3Bool) => Z3Bool, flag: Z3Bool, shown: readonly string[]): Z3Bool[] {
  if (shown.length === 0 || shown.includes('true')) {
    return [];
  }
  if (shown.includes('NaN')) {
    return [flag];
  }
  return shown.includes('false') && shown.length === 1 ? [] : [not(flag)];
}

async function pinned({ conditions, query, options, engine }: Checked): Promise<string> {
  const { z3, encoding, facts, asked } = await encoded(conditions, query, options);
  const pins: Z3Bool[] = [];
  const notNumbers = new Set<string>();
  let named = 0;
  for (const [id, atom] of encoding.atoms as Map<string, Z3Expression>) {
    if (id.startsWith(NOT_A_NUMBER)) {
      pins.push(...flagPins(z3.Not, atom as Z3Bool, shownValues(engine, id.slice(NOT_A_NUMBER.length))));
      continue;
    }
    const truth = id.startsWith('truth:');
    if (!truth && !id.startsWith('value:')) {
      continue;
    }
    const label = id.slice(id.indexOf(':') + 1);
    for (const value of shownValues(engine, label)) {
      if (value === 'NaN') {
        notNumbers.add(label);
        continue;
      }
      if ((value === 'true' || value === 'false') !== truth) {
        continue;
      }
      named += 1;
      if (z3.isBool(atom)) {
        pins.push(value === 'true' ? atom : z3.Not(atom));
      } else if (z3.isBitVec(atom)) {
        const span = 1n << BigInt(atom.size());
        pins.push(atom.eq(z3.BitVec.val(((BigInt(value) % span) + span) % span, atom.size())));
      } else if (z3.isArith(atom)) {
        pins.push(atom.eq(z3.isInt(atom) ? z3.Int.val(BigInt(value)) : z3.Real.val(rational(value))));
      }
    }
  }
  const shown = engine === '' ? 0 : engine.split(', ').length;
  if (named + notNumbers.size !== shown) {
    return `unmatched ${String(shown - named - notNumbers.size)}`;
  }
  const solver = new z3.Solver();
  solver.add(...facts, z3.Not(asked), ...pins);
  const result = await solver.check();
  solver.release();
  return result;
}

const [file] = process.argv.slice(2);
const tally = new Map<string, number>();
for (const line of readFileSync(file ?? '', 'utf8').trim().split('\n')) {
  const row = JSON.parse(line) as Checked;
  const result = await pinned(row);
  tally.set(result, (tally.get(result) ?? 0) + 1);
  if (result !== 'sat') {
    console.log(result, row.engine);
  }
}
console.log(Object.fromEntries(tally));
process.exit(0);
