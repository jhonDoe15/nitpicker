import { describe, expect, it } from 'vitest';
import { indexMutationFacts } from '../facts.mts';
import { generatedAccessor, generatedMember } from '../member-rules.mts';
import { SOURCE_RULES } from '../rules.mts';
import type { ClassFacts, Mutant, RuleContext } from '../typed/fact-types.mts';

const mutant: Mutant = {
  className: 'a.B',
  method: 'setName',
  methodDescription: '()V',
  mutatorName: 'VoidMethodCallMutator',
  description: 'removed call',
  line: 3,
};

function classWith(setter: boolean): ClassFacts {
  return {
    name: 'a.B',
    kind: 'class',
    start: 1,
    headerEnd: 1,
    init: false,
    functions: [],
    properties: [{ name: 'name', getter: false, setter, delegated: false, start: 1, end: 9 }],
  };
}

const context = (over: Partial<RuleContext>): RuleContext => ({
  mutant,
  file: undefined,
  cls: undefined,
  declared: new Set(),
  siblings: new Set(),
  ...over,
});

describe('a mutant of a property accessor', () => {
  it.each([
    ['generated', false, true],
    ['written by hand', true, false],
  ])('is left out only when the setter is %s', (_case, setter, expected) => {
    expect(generatedAccessor(context({ cls: classWith(setter) }))).toBe(expected);
  });
});

describe('a mutant in the class header', () => {
  it.each([
    ['generated', false, true],
    ['the setter written by hand', true, false],
  ])('is left out only when the member is %s', (_case, setter, expected) => {
    const inHeader = context({ mutant: { ...mutant, line: 1 }, cls: classWith(setter) });

    expect(generatedMember(inHeader)).toBe(expected);
  });
});

describe('an assignment to the coroutine state field', () => {
  it('is left out of a suspend function whose class is unknown', () => {
    const rule = SOURCE_RULES.find(([name]) => name === 'coroutine-state-field')?.[1];
    const assignment = {
      ...mutant,
      method: 'load',
      methodDescription: '(Lkotlin/coroutines/Continuation;)Ljava/lang/Object;',
      description: 'Removed assignment to member variable label',
    };

    expect(rule?.(context({ mutant: assignment }))).toBe(true);
  });
});

describe('mutation facts with an entry that lacks its file', () => {
  it('say which keys are missing', () => {
    expect(() => indexMutationFacts({ files: [{}] })).toThrow(
      'the entry of a file lacks file, lines',
    );
  });
});
