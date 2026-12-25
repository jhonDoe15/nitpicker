import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../engine/engine-binary.mts';
import { decide } from '../../../logic/decide.mts';
import { decidedAhead } from '../../../logic/sync/ahead/decided-ahead.mts';
import { decideSync } from '../../../logic/sync/decide-sync.mts';
import { binary, countQuestions, name, number } from '../../../logic/test-support/build.mts';
import type { DecisionQuestion } from '../../../logic/typed/solver-types.mts';
import { findNearDuplicates } from '../../../near-duplicates/engine.mts';
import { proveSameLogicWith } from '../../../near-duplicates/proof/prove.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import { solverAnswers } from './engine-answers.mts';

function requestsOf(label: string, explained = 0): [string, DecisionQuestion][] {
  return countQuestions(label).map(([conditions, query], index): [string, DecisionQuestion] => [
    `question ${String(index)}`,
    { explain: index < explained, conditions, query, options: {} },
  ]);
}

const withEngine = findEngine(process.env) !== undefined;
const REORDERED_GUARDS = `
function shippingCost(express, member, weight, limit) {
  if (weight <= 0) {
    throw new RangeError('weight must be positive');
  }
  if (express && member) {
    return quote('express-member', weight, limit);
  }
  if (express) {
    return quote('express', weight, limit);
  }
  return weight > limit ? quote('freight', weight, limit) : quote('parcel', weight, limit);
}
function deliveryCost(isExpress, isMember, kilos, max) {
  if (kilos <= 0) {
    throw new RangeError('weight must be positive');
  }
  if (isExpress && !isMember) {
    return quote('express', kilos, max);
  }
  if (isExpress) {
    return quote('express-member', kilos, max);
  }
  return kilos > max ? quote('freight', kilos, max) : quote('parcel', kilos, max);
}
function swappedCost(isExpress, isMember, kilos, max) {
  if (kilos <= 0) {
    throw new RangeError('weight must be positive');
  }
  if (isExpress) {
    return quote('express', kilos, max);
  }
  if (isExpress && isMember) {
    return quote('express-member', kilos, max);
  }
  return kilos > max ? quote('freight', kilos, max) : quote('parcel', kilos, max);
}
`;
const MISSING = '/nonexistent/nitpicker-engine';
const REQUIRED = { NITPICKER_SOLVER_ENGINE: 'required' };

function engineAt(binary: string, extra: Readonly<Record<string, string>> = {}) {
  return { NITPICKER_ENGINE: binary, ...extra };
}

let folder: string;

beforeAll(() => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-solver-stub-'));
});

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

function stubEngine(results: readonly unknown[], status = 0): string {
  const binary = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
  const lines = results.map((result) => JSON.stringify({ result })).join('\n');
  writeFileSync(
    binary,
    `#!${process.execPath}\n` +
      `require('node:fs').writeFileSync(process.argv[6], ${JSON.stringify(lines)});\n` +
      `process.exit(${String(status)});\n`,
  );
  chmodSync(binary, 0o755);
  return binary;
}

describe('solverAnswers', () => {
  it.skipIf(!withEngine)(
    'answers what the engine settles, like decide, and leaves the open ones out',
    async () => {
      const expected = await Promise.all(
        countQuestions('engine').map(([conditions, query]) => decide(conditions, query)),
      );
      const requests = requestsOf('engine');
      const answer = solverAnswers({ ...process.env, NITPICKER_SOLVER_ENGINE: 'on' });

      expect(answer?.(requests)).toEqual(
        requests
          .map(([id], index): [string, unknown] => [id, expected[index]])
          .filter(([, result]) => result !== 'open'),
      );
    },
  );

  it.skipIf(!withEngine)('shows a number that breaks the claim, or proves there is none', () => {
    const answer = solverAnswers({ ...process.env, NITPICKER_SOLVER_ENGINE: 'on' });
    const count = name('count');
    const claims = [binary('>', count, number('20')), binary('>', count, number('5'))];
    const conditions = [binary('===', count, number('10'))];
    const requests = claims.map((query, index): [string, DecisionQuestion] => [
      `claim ${String(index)}`,
      { explain: true, conditions, query, options: {} },
    ]);

    expect(answer?.(requests)).toEqual([
      ['claim 0', 'name:"count" = 10.0'],
      ['claim 1', 'none'],
    ]);
  });

  it('is not there when the engine is switched off', () => {
    expect(solverAnswers({ NITPICKER_SOLVER_ENGINE: 'off' })).toBeUndefined();
  });

  it.skipIf(!withEngine)('finds the same things with the engine on and off', () => {
    const asked = countQuestions('same');
    const run = () => asked.map(([conditions, query]) => decideSync(conditions, query));
    const answerFirst = solverAnswers(process.env);

    expect(decidedAhead(run, { decisionWorkers: 2, answerFirst })).toEqual(
      decidedAhead(run, { decisionWorkers: 2 }),
    );
  });

  it.skipIf(!withEngine)('proves and refutes the same near-duplicates as Z3 alone', () => {
    const units = javascriptUnits(REORDERED_GUARDS);
    const proveLogic = proveSameLogicWith(solverAnswers(process.env));

    expect(findNearDuplicates(units, { proveLogic })).toEqual(findNearDuplicates(units));
  });

  it('fails when a required engine cannot run, and is not there when it is optional', () => {
    expect(() => solverAnswers(engineAt(MISSING, REQUIRED))).toThrow(
      'NITPICKER_SOLVER_ENGINE=required, but',
    );
    expect(solverAnswers(engineAt(MISSING))).toBeUndefined();
  });
});

describe('solverAnswers with a stub engine', () => {
  it('keeps the settled answers of the verdict questions, in the order asked', () => {
    const answer = solverAnswers(engineAt(stubEngine(['true', 7, 'open', 'false'])));

    expect(answer?.(requestsOf('stub'))).toEqual([
      ['question 0', 'true'],
      ['question 3', 'false'],
    ]);
  });

  it('starts no engine without a question', () => {
    const answer = solverAnswers(engineAt(stubEngine([], 2), REQUIRED));

    expect(answer?.([])).toEqual([]);
  });

  it('keeps the counterexamples and the proofs that there is none, but not the open ones', () => {
    const answer = solverAnswers(engineAt(stubEngine(['name:"x" = 3.0', 'none', 'open', ''])));

    expect(answer?.(requestsOf('explained', 4))).toEqual([
      ['question 0', 'name:"x" = 3.0'],
      ['question 1', 'none'],
      ['question 3', ''],
    ]);
  });

  it('leaves every question to Z3 when the engine fails, and fails when it is required', () => {
    const binary = stubEngine(['true'], 2);
    const optional = solverAnswers(engineAt(binary));
    const required = solverAnswers(engineAt(binary, REQUIRED));

    expect(optional?.(requestsOf('failing'))).toEqual([]);
    expect(() => required?.(requestsOf('failing'))).toThrow('logic-decide ended with 2');
  });
});
