import { describe, expect, it } from 'vitest';
import { canReuseBuild } from './reusable-build.mts';
import { replyingContext } from '../../test-support/cargo-messages.mts';

const MEMBER = { id: 'path+file:///tmp/head#shop@0.1.0', source: null };
const REGISTRY = { id: 'itoa', source: 'registry+https://github.com/rust-lang/crates.io-index' };
const BY_PATH = { id: 'path+file:///tmp/head/helper#0.1.0', source: null };

function reusable(
  packages: readonly object[],
  { liveRoot = '/work', status = 0 }: { liveRoot?: string; status?: number } = {},
): boolean {
  const stdout = JSON.stringify({ packages, workspace_members: [MEMBER.id] });
  const { context } = replyingContext('/tmp/head', { status, stdout, stderr: '' });
  return canReuseBuild({ ...context, liveRoot });
}

describe('canReuseBuild', () => {
  it('is so when everything but the workspace members comes from a registry or Git', () => {
    expect(reusable([MEMBER, REGISTRY])).toBe(true);
  });

  it('is not so when a package that is no member is built by path', () => {
    expect(reusable([MEMBER, REGISTRY, BY_PATH])).toBe(false);
  });

  it('is not so when cargo cannot name the packages', () => {
    expect(reusable([MEMBER], { status: 101 })).toBe(false);
  });

  it('is always so for the project itself, whose path stays the same', () => {
    expect(reusable([MEMBER, BY_PATH], { liveRoot: '/tmp/head' })).toBe(true);
  });
});
