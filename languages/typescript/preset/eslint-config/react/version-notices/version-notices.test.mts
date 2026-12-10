import { describe, expect, it } from 'vitest';
import { useProjects } from '../../../../../../core/init/test-support/projects.mts';
import { dependencyVersionNotices } from './version-notices.mts';

const project = useProjects();

function manifest(dependencies: Readonly<Record<string, string>>): string {
  return JSON.stringify({ name: 'app', dependencies });
}

describe('the dependency version notices', () => {
  it('names the React version and where it was read from', () => {
    const projectRoot = project({
      'package.json': manifest({ react: '^17.0.0' }),
      'yarn.lock': 'react@^17.0.0:\n  version "17.0.2"\n',
    });

    expect(dependencyVersionNotices({ config: {}, projectRoot })).toEqual([
      'Detected react 17.0.2 (lockfile)',
    ]);
  });

  it('names the declared range when nothing more precise is known', () => {
    const projectRoot = project({ 'package.json': manifest({ react: '^18.2.0' }) });

    expect(dependencyVersionNotices({ config: {}, projectRoot })).toEqual([
      'Detected react ^18.2.0 (declared)',
    ]);
  });

  it('says nothing when the React rules are off', () => {
    const projectRoot = project({ 'package.json': manifest({ react: '^18.2.0' }) });

    expect(
      dependencyVersionNotices({ config: { react: { enabled: false } }, projectRoot }),
    ).toEqual([]);
    expect(
      dependencyVersionNotices({
        config: {},
        projectRoot: project({ 'package.json': manifest({}) }),
      }),
    ).toEqual([]);
  });

  it('says nothing when the React rules are forced on but no version is known', () => {
    const projectRoot = project({ 'package.json': manifest({}) });

    expect(dependencyVersionNotices({ config: { react: { enabled: true } }, projectRoot })).toEqual(
      [],
    );
  });
});
