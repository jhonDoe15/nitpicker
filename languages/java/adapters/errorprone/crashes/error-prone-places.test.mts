import { afterEach, describe, expect, it, vi } from 'vitest';
import { projectRelative } from './error-prone-places.mts';

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('projectRelative', () => {
  it('makes a path relative to each root it sits under', () => {
    expect(projectRelative('/work/app/src/A.java', ['/work/app', '/other'])).toEqual([
      'src/A.java',
    ]);
  });

  it('matches a Windows path under a root with another letter case', () => {
    vi.stubGlobal('process', { ...process, platform: 'win32' });

    expect(projectRelative('C:\\Work\\App\\src\\A.java', ['c:/work/app/', 'D:/other'])).toEqual([
      'src/A.java',
    ]);
  });

  it('matches no path outside the roots', () => {
    vi.stubGlobal('process', { ...process, platform: 'linux' });

    expect(projectRelative('/elsewhere/A.java', ['/work/app'])).toEqual([]);
  });
});
