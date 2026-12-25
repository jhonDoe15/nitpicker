import { describe, expect, it } from 'vitest';
import {
  commitHead,
  compare,
  createMoveRepositories,
  filler,
  write,
} from '../test-support/moves/move-repositories.mts';

const createRepository = createMoveRepositories();

describe('a rule a tool did not run on either side', () => {
  const refused = `// FINDING ${JSON.stringify({
    identity: 'rule-not-run:Probe',
    rule: 'rule-not-run',
    classification: 'descriptive',
  })}\n`;

  it('is named in the notices though the base had it too', async () => {
    const root = createRepository({ 'src/a.mjs': `${filler('a')}${refused}` });
    write(root, { 'src/a.mjs': `${filler('a')}${refused}${filler('b')}` });
    commitHead(root);

    const report = await compare(root);

    expect(report.newFindings).toEqual([]);
    expect(report.summary['notices']).toEqual([expect.stringContaining('probe/rule-not-run:')]);
  });
});
