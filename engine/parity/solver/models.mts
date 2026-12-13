// Checks the engine's counterexamples with the JavaScript solver: each shown value is pinned on its unknown, and
// the conditions with the query denied must still be satisfiable. Unshown unknowns (not-a-number flags, literals)
// stay free.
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

async function pinned({ conditions, query, options, engine }: Checked): Promise<string> {
  const { z3, encoding, facts, asked } = await encoded(conditions, query, options);
  const pins: Z3Bool[] = [];
  let named = 0;
  for (const [id, atom] of encoding.atoms as Map<string, Z3Expression>) {
    const truth = id.startsWith('truth:');
    if (!truth && !id.startsWith('value:')) {
      continue;
    }
    const label = id.slice(id.indexOf(':') + 1);
    for (const value of shownValues(engine, label)) {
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
  if (named !== shown) {
    return `unmatched ${String(shown - named)}`;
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
