import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { newMemberFindings } from './new-members.mts';

const { createGitRepository } = useGitFixtures();

const STATUS = "export type Status = 'open' | 'paid';\n";
const LABEL = [
  "import type { Status } from './status';",
  'export function label(status: Status) {',
  '  switch (status) {',
  "    case 'open': return 'Open';",
  "    case 'paid': return 'Paid';",
  "    default: return '';",
  '  }',
  '}',
].join('\n');

const MESSAGE =
  'This change adds `held` to `Status`, and this switch, which names every earlier member, sends it to its ' +
  "`default` without a word. Add a `case 'held'`, also when the default is right for it " +
  "(`case 'held': default:`), and let the default call an `assertNever` helper so that the next member is noticed.";

function trees(status: string) {
  const base = { 'src/status.ts': STATUS, 'src/label.ts': LABEL };
  const head = { ...base, 'src/status.ts': status };
  return {
    projectRoot: createGitRepository(head).root,
    files: Object.keys(head),
    baselineRoot: createGitRepository(base).root,
    baseFiles: Object.keys(base),
  };
}

describe('new members', () => {
  it.skipIf(findEngine(engineEnvironment()) === undefined)('reports what the engine finds', () => {
    const given = trees(STATUS.replace(';', " | 'held';"));
    const findings = newMemberFindings('repository-hygiene', given);
    expect(findings).toEqual([
      {
        tool: 'repository-hygiene',
        identity: `new-member-hits-default|src/label.ts|${MESSAGE}`,
        message:
          `${MESSAGE} If this is intended, add {"rule":"new-member-hits-default","paths":["src/label.ts"],` +
          '"reason":"..."} to "exceptions" in nitpicker.config.json.',
        rule: 'new-member-hits-default',
        path: 'src/label.ts',
        location: { line: 6 },
        classification: 'descriptive',
      },
    ]);
  });

  it('does not start the engine without a base or without sources', () => {
    const { projectRoot, files, baselineRoot } = trees(STATUS);
    const alone = { projectRoot, files };
    const documents = { projectRoot, files: ['README.md'], baselineRoot, baseFiles: ['README.md'] };
    expect(newMemberFindings('repository-hygiene', alone, '/no/such/engine')).toEqual([]);
    expect(newMemberFindings('repository-hygiene', documents, '/no/such/engine')).toEqual([]);
  });
});
