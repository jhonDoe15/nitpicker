import { describe, expect, it } from 'vitest';
import { evaluateDuplicates } from '../rules/duplicates.mts';
import { clonePartnerPath, functionNameOf, RENAMED_IDENTITY_PREFIX } from './matching.mts';

describe('clonePartnerPath', () => {
  it('names the other file of the pair for a clone and its size metrics', () => {
    const findings = evaluateDuplicates(
      [
        {
          first: { file: 'b|c:d.java', line: 8 },
          second: { file: 'a.java', line: 3 },
          fragment: 'x',
          lines: 6,
          tokens: 60,
        },
      ],
      'duplicates',
    );

    expect(findings.map((finding) => [finding.path, clonePartnerPath(finding)])).toEqual([
      ['a.java', 'b|c:d.java'],
      ['a.java', 'b|c:d.java'],
      ['a.java', 'b|c:d.java'],
    ]);
  });

  it('names the other file of the pair for a renamed clone and a CPD clone', () => {
    expect(
      [RENAMED_IDENTITY_PREFIX, 'cpd:'].map((kind) =>
        clonePartnerPath({
          rule: 'duplicate-clone',
          path: 'a.py',
          identity: `${kind}pair:a.py|b.py:fragment:x:occurrence:1`,
        }),
      ),
    ).toEqual(['b.py', 'b.py']);
  });

  it('has no partner for other findings', () => {
    expect(
      clonePartnerPath({ rule: 'duplicate-clone', path: 'a.java', identity: 'something' }),
    ).toBeUndefined();
    expect(
      clonePartnerPath({
        rule: 'other',
        path: 'a.java',
        identity: 'pair:a.java|b.java:fragment:x',
      }),
    ).toBeUndefined();
    expect(
      clonePartnerPath({ rule: 'duplicate-clone', path: 'a.java', identity: 'pair:a.java|b.java' }),
    ).toBeUndefined();
  });
});

describe('functionNameOf', () => {
  it.each([
    ['plain', 'plain'],
    ['a.b.Box#run', 'Box.run'],
    ['a.b.Box#<init>()', 'Box.Box'],
    ['a.Box$In#<init>', 'Box.In.In'],
    ['a.Box$In#new', 'Box.In.In'],
    ['a.Box#lambda$run$0', 'Box.run'],
  ])('names the pit symbol %s as %s', (symbol, name) => {
    expect(functionNameOf({ tool: 'pit', symbol })).toBe(name);
  });
});
