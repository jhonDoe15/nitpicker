import { describe, expect, it } from 'vitest';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { writeFiles } from '../../git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../git/test-support/git-repository.mts';
import { withEnclosingFunctions } from './enclosing-functions.mts';

const { temporaryRoot } = useGitFixtures();
const FILE = 'src/cart.ts';

function findingAt(line: number | undefined, classification: 'enforceable' | 'descriptive') {
  return {
    tool: 'lint',
    rule: 'rule',
    path: FILE,
    identity: `${classification}:${String(line)}`,
    classification,
    message: 'Fix it.',
    ...(line === undefined ? {} : { location: { line } }),
  };
}

function project(): string {
  const root = temporaryRoot('nitpicker-enclosing-');
  writeFiles(root, { [FILE]: 'const a = 1;\nexport function total() {\n  return a;\n}\n' });
  return root;
}

describe('withEnclosingFunctions', () => {
  it.skipIf(findEngine(engineEnvironment()) === undefined)(
    'names the function of a failing finding and leaves the others as they are',
    () => {
      const inside = findingAt(3, 'enforceable');
      const others = [
        findingAt(1, 'enforceable'),
        findingAt(3, 'descriptive'),
        findingAt(undefined, 'enforceable'),
      ];

      expect(withEnclosingFunctions([inside, ...others], project())).toEqual([
        { ...inside, enclosingFunction: { name: 'total', startLine: 2, endLine: 4 } },
        ...others,
      ]);
    },
  );

  it('changes nothing without a checkout or an engine', () => {
    const findings = [findingAt(3, 'enforceable')];

    expect(withEnclosingFunctions(findings, undefined)).toBe(findings);
    expect(withEnclosingFunctions(findings, project(), { NITPICKER_ENGINE: 'off' })).toEqual(
      findings,
    );
  });
});
