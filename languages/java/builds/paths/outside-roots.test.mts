import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { leftDetectorNotes } from '../spotbugs/left/left-detectors.mts';
import { isInOutsideRoot, javaRunNotes, outsideRootNotes } from './outside-roots.mts';

const made: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
  for (const folder of made.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

function reportRootWith(manifest: object): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-outside-roots-'));
  made.push(root);
  mkdirSync(root, { recursive: true });
  writeFileSync(path.join(root, 'manifest.json'), JSON.stringify(manifest));
  return root;
}

describe('isInOutsideRoot', () => {
  const manifest = { outsideSourceRoots: ['../../shared/src/main/java'] };

  it('matches a file under an outside folder, resolved from the module folder', () => {
    const place = { roots: ['/repo/services/orders'], moduleDir: 'app', manifest };

    expect(
      [
        '/repo/services/shared/src/main/java/demo/A.java',
        '/repo/services/shared/src/main/javaX/demo/A.java',
        '/repo/services/orders/app/src/main/java/demo/A.java',
      ].map((file) => isInOutsideRoot(file, place)),
    ).toEqual([true, false, false]);
  });

  it('matches nothing when the manifest names no outside folder', () => {
    expect(
      isInOutsideRoot('/repo/shared/A.java', { roots: ['/repo/app'], moduleDir: '', manifest: {} }),
    ).toBe(false);
  });
});

describe('outsideRootNotes', () => {
  it('names each outside folder once, from the project folder, with the reason for its build tool', () => {
    const gradle = reportRootWith({ outsideSourceRoots: ['../shared/src/main/java'] });
    const again = reportRootWith({ outsideSourceRoots: ['../../shared/src/main/java'] });
    const maven = reportRootWith({ build: 'maven', outsideSourceRoots: ['../common/src'] });
    const none = reportRootWith({});

    const notes = outsideRootNotes([
      { dir: '', reportRoot: gradle },
      { dir: 'app', reportRoot: again },
      { dir: 'api', reportRoot: maven },
      { dir: 'web', reportRoot: none },
      { dir: 'gone', reportRoot: path.join(none, 'missing') },
    ]);

    expect(notes.map(({ tool }) => tool)).toEqual(['java', 'java']);
    expect(notes.map(({ message }) => message.split(', so ')[0])).toEqual([
      'The source folder ../shared/src/main/java is outside the project folder',
      'The source folder common/src is outside its Maven module folder',
    ]);
  });
});

describe('javaRunNotes', () => {
  it('names the SpotBugs detectors that ran nowhere', () => {
    const reportRoot = reportRootWith({});
    writeFileSync(path.join(reportRoot, 'spotbugs-engine.sarif'), '{}');
    const module = { dir: '', reportRoot, project: ':', manifest: {} };

    const notes = javaRunNotes([module], reportRoot, {});

    expect(notes).toStrictEqual(leftDetectorNotes([reportRoot], {}));
    expect(notes).toHaveLength(1);
  });

  it('reads the environment of the run when none is given', () => {
    const reportRoot = reportRootWith({});
    writeFileSync(path.join(reportRoot, 'spotbugs-engine.sarif'), '{}');
    vi.stubEnv('NITPICKER_SPOTBUGS_JVM', '1');

    expect(javaRunNotes([{ dir: '', reportRoot }], reportRoot)).toStrictEqual([]);
  });
});
