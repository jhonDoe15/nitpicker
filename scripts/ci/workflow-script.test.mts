import { describe, expect, it } from 'vitest';
import { PULL_REQUEST, listChanges } from './workflow-script.mts';
import { actionsScript } from '../test-support/actions-script.mts';

const WORKFLOW = '.github/workflows/java-e2e.yml';

describe('listChanges', () => {
  it('lists each changed file with the old path of a renamed one', async () => {
    const { script } = actionsScript(WORKFLOW, {
      eventName: PULL_REQUEST,
      files: [
        { filename: 'core/new.mts', previous_filename: 'core/old.mts' },
        { filename: 'a.md' },
      ],
    });

    expect(await listChanges(script)).toEqual({
      entries: [['core/new.mts', 'core/old.mts'], ['a.md']],
      total: 2,
    });
  });

  it('warns with the text of a failure that is not an error', async () => {
    const { calls, script } = actionsScript(WORKFLOW, {
      eventName: PULL_REQUEST,
      failure: 'secondary rate limit',
    });

    expect(await listChanges(script)).toBeUndefined();
    expect(calls.slice(1)).toEqual([
      ['warning', "Listing the pull request's files failed: secondary rate limit"],
    ]);
  });
});
