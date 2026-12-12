import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { IDIOM_ENGINE_RULES } from './idiom-engine-rules.mts';

const { temporaryRoot } = useGitFixtures();

function effectFact(validation: readonly string[]): Record<string, string> | undefined {
  const directory = temporaryRoot('nitpicker-engine-effect-');
  const filename = path.join(directory, 'src', 'a.ts');
  const policy = path.join(directory, 'policy.json');
  mkdirSync(path.dirname(filename));
  writeFileSync(filename, '');
  writeFileSync(policy, JSON.stringify({ libraries: { validation, logger: [] } }));
  const rule = new Map(IDIOM_ENGINE_RULES).get('effect-prefer-match');
  return rule?.facts?.(filename, [], {
    root: directory,
    environment: { [HEAD_POLICY_ENV]: policy },
  });
}

describe('facts of the idiom rules on the engine', () => {
  it('tells the Effect rules that the file uses the effect library', () => {
    expect(effectFact(['effect'])).toEqual({ effect: 'true' });
  });

  it('keeps the Effect rules quiet for other validation libraries', () => {
    expect(effectFact(['zod'])).toEqual({ effect: 'false' });
  });
});
