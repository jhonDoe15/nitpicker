import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { captureOutput } from '../../../diff/reporting/test-support/output-capture.mts';
import type { PlanProject } from '../../project-types.mts';
import { sharedCone } from './shared-head.mts';

const { createGitRepository } = useGitFixtures();

const REPOSITORY = {
  'services/orders/settings.gradle': "rootProject.name = 'orders'\n",
  'services/billing/settings.gradle.kts': 'include("api")\n',
  'services/legacy/settings.gradle': "apply from: '../common.gradle'\n",
  'web/package.json': '{}\n',
};

function sharer(root: string, repoPath: string): PlanProject {
  return {
    path: repoPath,
    repoPath,
    absolute: path.join(root, repoPath),
    overlay: undefined,
    preset: 'java',
    sharedFiles: [],
  };
}

function coneOf(folders: readonly string[], all = true) {
  const repository = createGitRepository(REPOSITORY);
  const output = captureOutput();
  const cone = sharedCone(
    repository.root,
    folders.map((folder) => sharer(repository.root, folder)),
    { options: { all }, stderr: output.stderr },
  );
  return { cone, stderr: output.stderrText };
}

describe('the cone of a shared head checkout', () => {
  it('is the union of the sharers when every one is a self-contained Gradle build', () => {
    expect(coneOf(['services/orders', 'services/billing'])).toEqual({
      cone: ['services/orders', 'services/billing'],
      stderr: '',
    });
  });

  it('is a full checkout when one sharer is not a Gradle build', () => {
    expect(coneOf(['services/orders', 'web'])).toEqual({ cone: undefined, stderr: '' });
  });

  it('is a full checkout, with a note, when one sharer reads outside its folder', () => {
    expect(coneOf(['services/orders', 'services/legacy'])).toEqual({
      cone: undefined,
      stderr:
        'nitpicker: the head checkout of services/legacy is a full checkout because services/legacy/settings.gradle reads a path outside services/legacy\n',
    });
  });

  it('is a full checkout outside --all snapshots, which have no full-checkout retry', () => {
    expect(coneOf(['services/orders', 'services/billing'], false)).toEqual({
      cone: undefined,
      stderr: '',
    });
  });
});
