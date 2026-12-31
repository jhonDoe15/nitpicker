import { realpathSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../test-support/temporary-roots.mts';
import { parseRunnerArguments } from '../runner-arguments.mts';

const temporary = temporaryRootMaker('nitpicker-compared-roots-');

describe('the folders a run is compared with', () => {
  it('resolves each one it is given and leaves out the others', () => {
    const root = temporary();

    const given = parseRunnerArguments(['--project-root', root, '--live-root', root]).policy;
    const none = parseRunnerArguments(['--project-root', root]).policy;

    expect([given.liveRoot, given.policyRoot, none.liveRoot, none.baselineRoot]).toEqual([
      realpathSync(root),
      undefined,
      undefined,
      undefined,
    ]);
  });
});
