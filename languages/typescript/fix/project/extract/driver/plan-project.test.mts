import { describe, expect, it } from 'vitest';
import { memoryContext, memoryProject } from '../../test-support/program-project.mts';
import type { Candidate, Strategy } from '../typed/extract-types.mts';
import { checkedReuseModules, planFile, unitNodeOf, verified } from './plan-project.mts';

const EDIT = { type: 'replace', path: 'src/a.ts', start: 0, end: 0, text: 'narrow' };
const WIDE = { ...EDIT, text: 'wide' };

function unsafe(texts: readonly string[]) {
  return (edits: readonly { readonly text: string }[]) =>
    edits.find(({ text }) => texts.includes(text))?.text;
}

describe('verified', () => {
  it.each([
    ['keeps a decline', { declined: 'no' }, [], { declined: 'no' }],
    ['keeps safe edits', { edits: [EDIT], widened: [WIDE] }, [], { edits: [EDIT] }],
    ['declines unsafe edits', { edits: [EDIT] }, ['narrow'], { declined: 'narrow' }],
    [
      'declines when the widened edits are unsafe too',
      { edits: [EDIT], widened: [WIDE] },
      ['narrow', 'wide'],
      { declined: 'wide' },
    ],
  ])('%s', (_name, planned, texts, result) => {
    expect(verified(planned, unsafe(texts))).toEqual(result);
  });

  it('takes the widened edits with a note', () => {
    expect(verified({ edits: [EDIT], widened: [WIDE] }, unsafe(['narrow']))).toEqual({
      edits: [WIDE],
      note: 'the literal values did not type-check as a union, so the shared function takes their base type',
    });
  });
});

describe('planFile', () => {
  it('plans nothing for a file the project does not have', () => {
    const project = memoryProject({ 'src/a.ts': '' });
    const strategy: Strategy<Candidate, undefined> = {
      candidatesOf: () => ({ candidates: [], notes: ['never read'] }),
      inputOf: () => undefined,
      extract: () => ({ edits: [] }),
    };
    const run = { project, context: memoryContext(project), strategy };
    expect(planFile('src/gone.ts', run)).toEqual({ fixes: [], notes: [] });
  });
});

describe('unitNodeOf', () => {
  it('fails for a unit without a syntax node', () => {
    expect(() =>
      unitNodeOf({ matches: [], notes: [], units: [], nodes: [] }, { name: 'a' }),
    ).toThrow(new TypeError('No syntax node for the unit a'));
  });
});

describe('checkedReuseModules', () => {
  const units = { nearDuplicateUnits: () => [] };
  const paths = { isReuseProductionPath: () => true };

  it('takes modules that have their functions', () => {
    expect(checkedReuseModules(units, paths)).toEqual({ units, paths });
  });

  it.each([
    [{}, paths],
    [units, {}],
  ])('rejects modules that miss theirs', (first, second) => {
    expect(() => checkedReuseModules(first, second)).toThrow(
      new TypeError('The reuse modules do not load'),
    );
  });
});
