import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { ExceptionEntry } from '../../../exceptions/finding-exceptions.mts';
import { sharedFactFindings } from '../evaluate.mts';

type Definition = {
  readonly file: string;
  readonly code: string;
  readonly untypedCode?: string;
};
type Facts = {
  readonly modules: readonly object[];
  readonly packages: readonly object[];
  readonly imports: readonly object[];
  readonly definitions: readonly Definition[];
};
type Case = {
  readonly name: string;
  readonly rule: string;
  readonly facts: Facts;
  readonly before?: readonly Definition[];
  readonly exceptions?: readonly ExceptionEntry[];
  readonly privateCopyFix?: string;
  readonly collisionFix?: string;
  readonly duplicatesAcrossPackages?: true;
  readonly siblingCopiesAcrossPackages?: true;
  readonly findings: readonly unknown[];
};

const { cases: CASES }: { readonly cases: readonly Case[] } = JSON.parse(
  readFileSync(new URL('reuse-cases.json', import.meta.url), 'utf8'),
);

function tokensOf(code: string): string[] {
  return code.split(' ').filter((token) => token !== '');
}

function withTokens(facts: Facts, definitions: readonly Definition[]): object {
  return {
    ...facts,
    definitions: definitions.map(({ code, untypedCode, ...definition }) => ({
      ...definition,
      tokens: tokensOf(code),
      ...(untypedCode === undefined ? {} : { untypedTokens: tokensOf(untypedCode) }),
    })),
  };
}

describe('the rules over definitions that the engine judges too', () => {
  it.each(CASES)(
    '$rule: $name',
    ({ rule, facts, before, exceptions = [], collisionFix, findings, ...options }) => {
      const found = sharedFactFindings(withTokens(facts, facts.definitions), {
        ...options,
        language: 'python',
        analyzerName: 'structure',
        rules: [rule],
        policy: { exceptions },
        ...(before === undefined ? {} : { baseline: { facts: withTokens(facts, before) } }),
        ...(collisionFix === undefined ? {} : { collisionFixFor: () => collisionFix }),
      });

      expect(JSON.parse(JSON.stringify(found))).toEqual(findings);
    },
  );
});
