import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { locatedTsrs, TSRS_VERSION } from './compiler-binary.mts';

const projectWith = useTempProjects('nitpicker-located-tsrs-');
const EXECUTABLE = process.platform === 'win32' ? 'tsrs.exe' : 'tsrs';
const MUSL = '@tsrs/linux-x64-musl';

function fetching(file: string | undefined) {
  const requests: string[] = [];
  const fetch = (build: {
    readonly name: string;
    readonly version: string;
  }): string | undefined => {
    requests.push(`${build.name}@${build.version}`);
    return file;
  };
  return { requests, fetch };
}

describe('the tsrs build a package folder gives', () => {
  it('is the installed build, fetched or not', () => {
    const root = projectWith({ [`node_modules/${MUSL}/${EXECUTABLE}`]: '' });
    const { requests, fetch } = fetching('/fetched/tsrs');

    expect(locatedTsrs(root, {}, fetch)(MUSL)).toBe(
      path.join(root, 'node_modules', MUSL, EXECUTABLE),
    );
    expect(requests).toEqual([]);
  });

  it('is fetched for a static musl build that is not installed', () => {
    const root = projectWith({ keep: '' });
    const { requests, fetch } = fetching('/fetched/tsrs');
    mkdirSync(path.join(root, 'node_modules'));
    writeFileSync(path.join(root, 'node_modules', 'keep'), '');

    expect(locatedTsrs(root, {}, fetch)(MUSL)).toBe('/fetched/tsrs');
    expect(requests).toEqual([`${MUSL}@${TSRS_VERSION}`]);
  });

  it('is nothing for a glibc build that is not installed', () => {
    const root = projectWith({ keep: '' });
    const { requests, fetch } = fetching('/fetched/tsrs');

    expect(locatedTsrs(root, {}, fetch)('@tsrs/linux-x64-gnu')).toBeUndefined();
    expect(requests).toEqual([]);
  });
});
