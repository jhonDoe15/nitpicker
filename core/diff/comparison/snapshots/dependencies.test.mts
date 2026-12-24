import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PACKAGE_ROOT as packageRoot } from '../../../tooling/tool-resolution.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { prepareShared } from './dependencies.mts';

const PACKAGE_ROOT: string = packageRoot;
const project = useTempProjects('nitpicker-shared-dependencies-');

describe('prepareShared', () => {
  it('prepares a shared side under its lock and leaves removal to its owner', () => {
    const manifests = {
      'package.json': '{"name":"fixture"}\n',
      'package-lock.json': '{"name":"fixture","lockfileVersion":3}\n',
    };
    const live = project({ ...manifests, 'node_modules/demo/index.js': '' });
    const snapshot = project(manifests);
    const lockPath = path.join(project({}), 'dependencies.lock');

    const prepared = prepareShared(
      { projectRoot: snapshot, liveProjectRoot: live, toolRoot: PACKAGE_ROOT },
      { lockPath, commitSha: 'head', root: snapshot },
      'base',
    );

    expect(prepared).toBeUndefined();
    expect(existsSync(path.join(snapshot, 'node_modules/demo/index.js'))).toBe(true);
    expect(existsSync(lockPath)).toBe(false);
  });
});
