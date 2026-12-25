import { describe, expect, it } from 'vitest';
import { findNearDuplicates, prepareUnit } from '../engine.mts';
import type { ProveLogic, Refutation, SkippedPair } from '../engine.mts';
import { present, tripleOf } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import { javascriptUnits } from '../test-support/javascript.mts';
import { inlinedTrees } from './inline.mts';
import { logicPairs } from './candidates.mts';
import { programOf } from './program.mts';
import { proveSameLogicWith } from './prove.mts';
import type { AnswerFirst } from '../../logic/sync/ahead/decided-ahead.mts';
import type { DecisionQuestion } from '../../logic/typed/solver-types.mts';

function found(source: string, overridable: readonly string[] = [], proveLogic?: ProveLogic) {
  const refuted: Refutation[] = [];
  const units = javascriptUnits(source).map((unit) =>
    overridable.includes(unit.name) ? { ...unit, final: false } : unit,
  );
  const searched = findNearDuplicates(units, { refuted, proveLogic });
  const findings = searched.map(({ verdict, proof, units }) => ({
    verdict,
    proof,
    units: units.map((id) => id.replace('sample.js#', '')),
  }));
  const refusals = refuted.map(({ units, subject, counterexample }) => ({
    units: units.map((id) => id.replace('sample.js#', '')),
    subject,
    counterexample,
  }));
  return { findings, refusals };
}

const LOAN_CHECKS = `
function hasOverdueLoop(loans, today) {
  audit.record('overdue', loans.length, today);
  for (const loan of loans) {
    if (!loan.returned && loan.due < today) {
      return true;
    }
  }
  return false;
}
function hasOverdueSome(loans, today) {
  audit.record('overdue', loans.length, today);
  return loans.some((loan) => !loan.returned && loan.due < today);
}
function allReturnedLoop(loans, today) {
  audit.record('returned', loans.length, today);
  metrics.count('returned-check', loans.length);
  for (const loan of loans) {
    if (!loan.returned) {
      return false;
    }
  }
  return true;
}
function allReturnedEvery(loans, today) {
  audit.record('returned', loans.length, today);
  metrics.count('returned-check', loans.length);
  return loans.every((loan) => loan.returned);
}
function someReturnedLookAlike(loans, today) {
  audit.record('returned', loans.length, today);
  metrics.count('returned-check', loans.length);
  return loans.some((loan) => loan.returned);
}
`;

const MODES = `
function pickMode(strict, cached, count, limit) {
  if (count === 0) {
    throw new RangeError('no items to send');
  }
  if (strict && cached) {
    return format('strict-cached', count, limit);
  }
  if (strict) {
    return format('strict', count, limit);
  }
  return count > limit ? format('batched', count, limit) : format('single', count, limit);
}
function chooseMode(isStrict, isCached, total, max) {
  if (total === 0) {
    throw new RangeError('no items to send');
  }
  if (isStrict && !isCached) {
    return format('strict', total, max);
  }
  if (isStrict) {
    return format('strict-cached', total, max);
  }
  return total > max ? format('batched', total, max) : format('single', total, max);
}
function swappedMode(isStrict, isCached, total, max) {
  if (total === 0) {
    throw new RangeError('no items to send');
  }
  if (isStrict) {
    return format('strict', total, max);
  }
  if (isStrict && isCached) {
    return format('strict-cached', total, max);
  }
  return total > max ? format('batched', total, max) : format('single', total, max);
}
`;

const HELPERS = `
function trimmed(text, limit) {
  if (text.length === 0) {
    return 'empty';
  }
  if (text.length > limit) {
    return text.slice(0, limit).trim();
  }
  return text.trim();
}
function isShort(text, limit) {
  return text.length <= limit && text.trim().length > 0;
}
function viaHelper(text, limit) {
  if (text === null) {
    throw new TypeError('missing text for the label');
  }
  return trimmed(text, limit);
}
function spelledOut(value, max) {
  if (value === null) {
    throw new TypeError('missing text for the label');
  }
  if (value.length === 0) {
    return 'empty';
  }
  if (value.length > max) {
    return value.slice(0, max).trim();
  }
  return value.trim();
}
function viaPredicate(text, limit) {
  if (isShort(text, limit)) {
    return text.toUpperCase().split(' ').join('-');
  }
  return text.toLowerCase().split(' ').join('_');
}
function predicateSpelledOut(text, limit) {
  if (text.length <= limit && text.trim().length > 0) {
    return text.toUpperCase().split(' ').join('-');
  }
  return text.toLowerCase().split(' ').join('_');
}
function computedArgument(text, limit) {
  if (isShort(text.trim(), limit)) {
    return text.toUpperCase().split(' ').join('-');
  }
  return text.toLowerCase().split(' ').join('_');
}
`;

describe('copies proved equal by library models', () => {
  it('matches a loop with the some or every call that replaces it, and not a look-alike', () => {
    expect(found(LOAN_CHECKS).findings).toEqual([
      { verdict: 'same', proof: undefined, units: ['allReturnedEvery', 'allReturnedLoop'] },
      { verdict: 'same', proof: undefined, units: ['hasOverdueLoop', 'hasOverdueSome'] },
    ]);
  });
});

describe('copies proved equal by the solver', () => {
  it('proves guards in another order equal and refutes a reordering that changes the result', () => {
    const counterexample = 'isStrict = true, isCached = true, total = -1.0';

    expect(found(MODES)).toEqual({
      findings: [
        { verdict: 'same', proof: 'logic', units: ['pickMode', 'chooseMode'] },
        { verdict: 'parameterizable', proof: undefined, units: ['swappedMode', 'chooseMode'] },
        { verdict: 'parameterizable', proof: undefined, units: ['swappedMode', 'pickMode'] },
      ],
      refusals: [
        { units: ['swappedMode', 'chooseMode'], subject: 'outcome 2', counterexample },
        { units: ['swappedMode', 'pickMode'], subject: 'outcome 2', counterexample },
      ],
    });
  });
});

describe('copies proved with the engine solver answering first', () => {
  it('takes the checks the engine settles and asks Z3 nothing about them', () => {
    const everyCheckHolds: AnswerFirst = (questions) =>
      questions.map(([id]): [string, unknown] => [id, 'true']);
    const proved = found(MODES, [], proveSameLogicWith(everyCheckHolds));

    expect(proved).toEqual({
      findings: [
        { verdict: 'same', proof: 'logic', units: ['pickMode', 'chooseMode'] },
        { verdict: 'same', proof: 'logic', units: ['swappedMode', 'chooseMode'] },
        { verdict: 'same', proof: 'logic', units: ['swappedMode', 'pickMode'] },
      ],
      refusals: [],
    });
  });

  it('asks Z3 what the engine leaves open, so the proof is the one Z3 gives alone', () => {
    const asked: [string, DecisionQuestion][] = [];
    const settlesNothing: AnswerFirst = (questions) => {
      asked.push(...questions);
      return [];
    };

    expect(found(MODES, [], proveSameLogicWith(settlesNothing))).toEqual(found(MODES));
    const ofOnePair = ['outcome 1', 'outcome 2', 'outcome 3', 'outcome 4'].flatMap((outcome) => [
      [outcome, false, []],
      [`${outcome}, explained`, true, []],
    ]);
    expect(asked.map(([id, { explain, conditions }]) => [id, explain, conditions])).toEqual([
      ...ofOnePair,
      ...ofOnePair,
      ...ofOnePair,
    ]);
  });
});

describe('copies proved equal after inlining same-file helpers', () => {
  it('inlines guard helpers and predicates, but not a call with a computed argument', () => {
    expect(found(HELPERS).findings).toEqual([
      { verdict: 'parameterizable', proof: undefined, units: ['viaPredicate', 'computedArgument'] },
      { verdict: 'same', proof: 'inlined', units: ['predicateSpelledOut', 'viaPredicate'] },
      { verdict: 'same', proof: 'inlined', units: ['spelledOut', 'viaHelper'] },
    ]);
  });

  it('inlines helpers in a change-scoped run, for the changed function and its partner', () => {
    const units = javascriptUnits(HELPERS);
    const findings = findNearDuplicates(units, { changed: ['sample.js#viaHelper'] });

    expect(findings.map(({ verdict, proof, units: pair }) => [verdict, proof, ...pair])).toEqual([
      ['same', 'inlined', 'sample.js#spelledOut', 'sample.js#viaHelper'],
    ]);
  });

  it('finds the same inlined pairs with or without the change scope', () => {
    const units = javascriptUnits(HELPERS);
    const scoped = findNearDuplicates(units, { changed: units.map(({ id }) => id) });

    expect(scoped).toEqual(findNearDuplicates(units));
  });

  it('leaves a helper alone when it can be overridden', () => {
    expect(found(HELPERS, ['isShort']).findings).toEqual([
      { verdict: 'parameterizable', proof: undefined, units: ['viaPredicate', 'computedArgument'] },
      { verdict: 'same', proof: 'inlined', units: ['spelledOut', 'viaHelper'] },
    ]);
  });

  it('inlines only calls whose arguments are names or literals', () => {
    expect([...inlinedTrees(javascriptUnits(HELPERS)).keys()]).toEqual([
      'sample.js#viaHelper',
      'sample.js#viaPredicate',
    ]);
  });

  it('leaves a helper alone when the file has two helpers of that name', () => {
    const units = javascriptUnits(HELPERS);
    const helper = present(units.find(({ name }) => name === 'isShort'));
    const twin = { ...helper, id: 'sample.js#Other.isShort', name: 'Other.isShort' };

    expect([...inlinedTrees([...units, twin]).keys()]).toEqual(['sample.js#viaHelper']);
  });

  it('leaves a pair unproved when a parameter has no readable type', () => {
    const failed: SkippedPair[] = [];
    const units = javascriptUnits(MODES).map((unit) => {
      const [returned, parameters, body] = tripleOf(unit.tree);
      const unreadable: TreeNode = {
        kind: 'expression',
        value: 'ERROR:Loan @Checked ... loans',
        children: [],
      };
      const children = [
        returned,
        { ...parameters, children: [...parameters.children.slice(0, -1), unreadable] },
        body,
      ];
      return { ...unit, tree: { ...unit.tree, children } };
    });

    const proofs = findNearDuplicates(units, { onSkipped: (skipped) => failed.push(skipped) }).map(
      ({ proof }) => proof,
    );

    expect(failed).toEqual([]);
    expect(proofs).not.toContain('logic');
    expect(found(MODES).findings.map(({ proof }) => proof)).toEqual([
      'logic',
      undefined,
      undefined,
    ]);
  });
});

describe('pairing functions whose guards give the same answers', () => {
  const units = javascriptUnits(LOAN_CHECKS).map((unit) => prepareUnit(unit));
  const guarded = present(
    javascriptUnits(`
      function pick(a, b) {
        if (a > 10) { return send(a, b, a.id, b.id, a.kind, 'big'); }
        if (b > 10) { return send(a, b, a.id, b.id, a.kind, 'bigger'); }
        return send(a, b, a.id, b.id, a.kind, 'small');
      }`)[0],
  );
  const twins = [prepareUnit(guarded), prepareUnit({ ...guarded, id: 'other' })];

  it('keeps a pair when only its second function is in scope', () => {
    expect(logicPairs(units, () => false)).toEqual([]);
    expect(logicPairs(twins, (position) => position === 1)).toEqual([1]);
  });
});

describe('reading a function as guards', () => {
  const programFrom = (body: string) => {
    const unit = present(javascriptUnits(`function read(a) {${body}}`)[0]);
    return programOf(unit, unit.tree);
  };

  it('gives up on a conditional assignment to a local that holds nothing yet', () => {
    expect(programFrom('let x; if (a) { x = 1; }').context.locals.get('x')).toBeUndefined();
  });

  it('has no statement left when the body only declares locals', () => {
    expect(programFrom('const x = a;').fallback).toEqual({ body: [] });
  });
});
