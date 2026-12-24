import { describe, expect, it } from 'vitest';
import { replyingContext } from '../test-support/cargo-messages.mts';
import { hasPackages, packageArguments, workspaceArguments } from './cargo-scope.mts';
import type { CargoWorkspace } from '../rust-types.mts';

function member(name: string, folder: string) {
  return { name, manifestPath: `${folder}/Cargo.toml`, edition: '2021', targets: [] };
}

const workspace: CargoWorkspace = {
  workspaceRoot: '/work',
  packages: [
    member('root', '/work'),
    member('core', '/work/crates/core'),
    member('derive', '/work/crates/core/derive'),
    member('core-extra', '/work/crates/core-extra'),
  ],
};
const FORMAT = { option: '--package', all: '--all' };

function scoped(projectRoot: string, nestedProjects?: string[]) {
  const { context } = replyingContext(projectRoot, { status: 0, stdout: '', stderr: '' });
  const scopedContext = { ...context, nestedProjects };
  return {
    workspace: workspaceArguments(scopedContext, workspace),
    packages: packageArguments(scopedContext, workspace, FORMAT),
    any: hasPackages(scopedContext, workspace),
  };
}

describe('the packages a cargo command checks', () => {
  it('are all of them at the root of a workspace that is one project', () => {
    expect(scoped('/work')).toEqual({ workspace: ['--workspace'], packages: ['--all'], any: true });
  });

  it('leave out the members that are projects of their own', () => {
    expect(scoped('/work', ['crates/core', 'web'])).toEqual({
      workspace: ['--workspace', '--exclude', 'core', '--exclude', 'derive'],
      packages: ['--package', 'core-extra', '--package', 'root'],
      any: true,
    });
  });

  it('are the package of the folder inside a member', () => {
    expect(scoped('/work/crates/core', ['derive'])).toEqual({
      workspace: [],
      packages: [],
      any: true,
    });
  });

  it('are none when every member is a project of its own', () => {
    const { context } = replyingContext('/work', { status: 0, stdout: '', stderr: '' });
    const members = { ...workspace, packages: workspace.packages.slice(1) };

    expect(hasPackages({ ...context, nestedProjects: ['crates'] }, members)).toBe(false);
  });
});
