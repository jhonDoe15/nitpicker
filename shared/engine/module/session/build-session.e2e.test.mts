import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { fieldOf, parseJson } from '../../../values/readers.mts';
import { useTempProjects } from '../../../test-support/temp-projects.mts';
import { findEngine } from '../../engine-binary.mts';
import { engineLaunch } from '../../engine-run.mts';
import { moduleLaunch } from '../module-launch.mts';
import { openBuildSessions } from './build-sessions.mts';
import { SESSIONS_VARIABLE } from './session-launch.mts';

const binary = findEngine(process.env);
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const projectWith = useTempProjects('nitpicker-build-session-');
const SOURCE = 'class A { void f() { int unused = 1; } }\n';

function reportsOf(root: string): { structure: string; classes: string; cpd: string } {
  return {
    structure: path.join(root, 'out/structure.json'),
    classes: path.join(root, 'out/classes.json'),
    cpd: path.join(root, 'out/cpd.xml'),
  };
}

function runFamilies(root: string): void {
  const reports = reportsOf(root);
  const launch = moduleLaunch(engineLaunch({}, 'detached'));
  const options = { binary: binary ?? '', environment: process.env };
  const sources = path.join(root, 'src/main/java');
  const waits = [
    launch(
      [
        'java-structure',
        '--structure',
        reports.structure,
        '--classes',
        reports.classes,
        '--project',
        root,
        sources,
      ],
      options,
    ),
    launch(['cpd', '--report', reports.cpd, sources], options),
  ];
  expect(waits.map((wait) => wait().status)).toEqual([0, 0]);
}

function sessionPid(directory: string): number {
  const [folder] = readdirSync(directory);
  const session = parseJson(
    readFileSync(path.join(directory, folder ?? '', 'session.json'), 'utf8'),
  );
  return Number(fieldOf(session, 'pid'));
}

describe.skipIf(!enabled)('the build session of the engine', () => {
  let sessions: ReturnType<typeof openBuildSessions>;
  beforeAll(() => {
    sessions = openBuildSessions();
  });
  afterAll(() => {
    sessions?.stop();
  });

  it('serves the families of a module, and a killed session leaves the next module to its caller', async () => {
    expect(typeof binary).toBe('string');
    const root = projectWith({ 'src/main/java/A.java': SOURCE });
    mkdirSync(path.join(root, 'out'));
    const directory = process.env[SESSIONS_VARIABLE] ?? '';

    runFamilies(root);
    const reports = reportsOf(root);
    const first = readFileSync(reports.structure, 'utf8');
    expect(readdirSync(directory)).toHaveLength(1);

    const pid = sessionPid(directory);
    process.kill(pid, 'SIGKILL');
    await vi.waitFor(() => {
      expect(() => process.kill(pid, 0)).toThrow('ESRCH');
    });
    rmSync(path.join(root, 'out'), { recursive: true });
    mkdirSync(path.join(root, 'out'));
    runFamilies(root);

    expect(existsSync(reports.cpd)).toBe(true);
    expect(readFileSync(reports.structure, 'utf8')).toBe(first);
  });
});
