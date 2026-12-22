import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  commitBranch,
  createWorkspace,
  gate,
  committedRepository,
  newFindings,
  removeWorkspace,
  toolErrors,
} from '../../../../core/test-support/gate-repository.mts';
import { BILLING_EDITED, COPIED_FILES, REUSE_FILES } from './test-support/go-reuse-fixtures.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';

await loadLanguages(['go']);

const goE2eEnabled = process.env['NITPICKER_GO_E2E'] === '1';

describe.skipIf(!goE2eEnabled)('Go preset copies across packages end to end', () => {
  let workspace: string;
  let single: string;
  let copied: string;
  beforeAll(() => {
    workspace = createWorkspace();
    single = committedRepository(workspace, REUSE_FILES);
    commitBranch(single, 'copied', COPIED_FILES);
    copied = committedRepository(workspace, { ...REUSE_FILES, ...COPIED_FILES });
    commitBranch(copied, 'drifted', { 'internal/billing/total.go': BILLING_EDITED });
  });
  afterAll(() => {
    removeWorkspace(workspace);
  });

  it('fails a small async function copied into another package', async () => {
    const result = await gate(single, 'copied');
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result)).toEqual([
      'facts/duplicate-definition internal/billing/total.go',
      'facts/duplicate-definition internal/report/score.go',
    ]);
  });

  it('fails a copy edited away from its unedited sibling', async () => {
    const result = await gate(copied, 'drifted');
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result)).toEqual(['facts/sibling-copy-edit internal/billing/total.go']);
  });
});
