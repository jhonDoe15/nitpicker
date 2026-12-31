import { mavenModule } from '../../maven/test-support/maven-module.mts';
import { ChildProcess, spawn } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { withEngineNoticesSync } from '../../../../shared/engine/notices/notice-scope.mts';
import {
  computeReusePart,
  jvmReuseAhead,
  launchReuseProcess,
  startReuseAhead,
  stopReuseAhead,
  takeAhead,
  takeReuseAhead,
} from './reuse-ahead.mts';
import { javaPolicyOf } from '../../adapters/typed/java-values.mts';
import type { MavenModule } from '../../maven/typed/maven-values.mts';
import { pollsWhile, REQUEST_FILE, RESULT_FILE, started, STATUS_FILE } from './reuse-files.mts';
import { pause } from '../../../../shared/engine/module/session/session-launch.mts';
import { reuseRequest } from './reuse-request.mts';
import { hasManySources, startMavenReuse } from './reuse-start.mts';
import {
  createReuseProjects,
  JAVA_ROOT,
  SINGLE_PROJECT,
} from '../../adapters/reuse/test-support/reuse-projects.mts';

const { project } = createReuseProjects();

const RULES = `package shop;

public class Rules {
  String size(int count) {
    if (count > 10) { return "many"; }
    if (count > 20) { return "lots"; }
    return "few";
  }

  private static String clean(String value) {
    return value.trim().toLowerCase();
  }
  public String label(String value) { return clean(value); }
}
`;
const COPY = `package shop.copy;

public class Copy {
  private static String clean(String value) {
    return value.trim().toLowerCase();
  }
  public String label(String value) { return clean(value); }
}
`;
const RULES_FILE = `${JAVA_ROOT}/shop/Rules.java`;

function reuseProject(limit = 20): string {
  return project({
    [RULES_FILE]: RULES.replace('count > 20', `count > ${String(limit)}`),
    [`${JAVA_ROOT}/shop/copy/Copy.java`]: COPY,
  });
}

function failingLaunch(folder: string): ChildProcess {
  writeFileSync(path.join(folder, REQUEST_FILE), '{');
  return launchReuseProcess(folder);
}

function requestFor(root: string): string {
  return reuseRequest(root, { projects: SINGLE_PROJECT, kotlin: false, policy: {} });
}

function rules(part: { readonly findings: readonly { readonly rule: string }[] } | undefined) {
  return part?.findings.map(({ rule }) => rule).toSorted();
}

describe('reuse facts computed ahead in a child process', () => {
  it('reads back what the run computes in-process', () => {
    const request = requestFor(reuseProject());

    startReuseAhead(request);
    const ahead = takeReuseAhead(request);

    expect(ahead).toEqual(computeReusePart(request));
    expect(rules(ahead)).toEqual([
      'decided-condition',
      'duplicate-definition',
      'duplicate-definition',
    ]);
  });

  it('falls back to computing in-process when the child fails, with the same findings', () => {
    const root = reuseProject();
    const request = requestFor(root);
    const options = { projects: SINGLE_PROJECT, kotlin: false, policy: {} };
    startReuseAhead(request);
    const fromChild = jvmReuseAhead(root, options);
    startReuseAhead(request, failingLaunch);

    expect(takeReuseAhead(request)).toBeUndefined();

    startReuseAhead(request, failingLaunch);
    expect(jvmReuseAhead(root, options)).toEqual(fromChild);
  });

  it('stops waiting for a child that is still running past its limit', () => {
    const request = requestFor(reuseProject());
    const folders: string[] = [];
    startReuseAhead(request, (folder) => {
      folders.push(folder);
      return new ChildProcess();
    });

    expect(takeAhead(request, 100)).toBeUndefined();
    expect(existsSync(folders[0] ?? '')).toBe(false);
  });

  it('drops a result whose sources changed after the child read them', async () => {
    const root = reuseProject();
    const request = requestFor(root);
    const folders: string[] = [];
    startReuseAhead(request, (folder) => {
      folders.push(folder);
      return launchReuseProcess(folder);
    });
    await vi.waitFor(
      () => {
        expect(existsSync(path.join(folders[0] ?? '', RESULT_FILE))).toBe(true);
      },
      { timeout: 60_000, interval: 50 },
    );
    writeFileSync(path.join(root, RULES_FILE), RULES.replace('count > 20', 'count > 5'));

    expect(takeReuseAhead(request)).toBeUndefined();
  });

  it('ignores a run started for other inputs', () => {
    const root = reuseProject();
    startReuseAhead(requestFor(root));

    expect(
      takeReuseAhead(reuseRequest(root, { projects: SINGLE_PROJECT, kotlin: true, policy: {} })),
    ).toBeUndefined();
  });

  it('removes the folder of a child that already exited without killing it', () => {
    stopReuseAhead();
    const folders: string[] = [];
    const exited = Object.assign(new ChildProcess(), { exitCode: 0 });
    const kill = vi.spyOn(exited, 'kill');
    startReuseAhead(requestFor(reuseProject()), (folder) => {
      folders.push(folder);
      return exited;
    });

    stopReuseAhead();

    expect({ killed: kill.mock.calls.length, folder: existsSync(folders[0] ?? '') }).toEqual({
      killed: 0,
      folder: false,
    });
  });
});

describe('a reuse run of the engine', () => {
  const GENERATED = '// Generated by the protocol buffer compiler.  DO NOT EDIT!\n';

  it('leaves out generated, vendored and configured files as the in-process run does', () => {
    const root = project({
      [RULES_FILE]: RULES,
      [`${JAVA_ROOT}/shop/copy/Copy.java`]: COPY,
      [`${JAVA_ROOT}/shop/made/Made.java`]: `${GENERATED}${COPY}`,
      [`${JAVA_ROOT}/shop/vendored/Vendored.java`]: COPY,
      [`${JAVA_ROOT}/shop/mapper/Mapped.java`]: COPY,
      'generatorConfig.xml':
        '<javaModelGenerator targetPackage="shop.mapper" targetProject="src/main/java"/>',
    });
    const request = requestFor(root);

    startReuseAhead(request);
    const ahead = takeReuseAhead(request);

    expect(ahead).toEqual(computeReusePart(request));
  });

  it('is dropped when a source changed after it was read', () => {
    const root = reuseProject(60);
    const request = requestFor(root);
    const added = vi.spyOn(started, 'add');
    startReuseAhead(request);
    const folder = added.mock.calls[0]?.[1].folder ?? '';
    added.mockRestore();
    for (const milliseconds of pollsWhile(() => !existsSync(path.join(folder, STATUS_FILE)), 50)) {
      pause(milliseconds);
    }
    writeFileSync(path.join(root, RULES_FILE), RULES.replace('many', 'most'));

    expect(takeReuseAhead(request)).toBeUndefined();
  });

  it('gives nothing when the engine stops at an error', () => {
    const request = reuseRequest(reuseProject(70), {
      projects: SINGLE_PROJECT,
      kotlin: false,
      policy: javaPolicyOf({ exceptions: [{ unknown: true }] }),
    });

    startReuseAhead(request);

    expect(takeReuseAhead(request)).toBeUndefined();
  });
});

describe('the engine notices of reuse facts computed ahead', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it.each([
    ['is off', 'off', 30, { notes: 3, failures: 0 }],
    ['fails', process.execPath, 40, { notes: 0, failures: 3 }],
  ])('reach the run as in-process when the engine %s', (_case, engine, limit, counts) => {
    vi.stubEnv('NITPICKER_ENGINE', engine);
    const request = requestFor(reuseProject(limit));
    const inProcess = withEngineNoticesSync(() => computeReusePart(request));

    const ahead = withEngineNoticesSync(() => {
      startReuseAhead(request);
      return takeReuseAhead(request) ?? computeReusePart(request);
    });

    expect(ahead).toEqual(inProcess);
    expect({ notes: ahead.runNotes.length, failures: ahead.failures.length }).toEqual(counts);
  });

  it('follow the engine setting of the run, not of the process', () => {
    vi.stubEnv('NITPICKER_ENGINE', process.execPath);
    const policy = { engineSetting: 'off' };
    const request = reuseRequest(reuseProject(50), {
      projects: SINGLE_PROJECT,
      kotlin: false,
      policy,
    });

    const inProcess = withEngineNoticesSync(() => computeReusePart(request));
    const ahead = withEngineNoticesSync(() => {
      startReuseAhead(request);
      return takeReuseAhead(request);
    });

    expect(ahead).toEqual(inProcess);
    expect(ahead.runNotes.map(({ tool }) => tool)).toEqual(['structure', 'structure', 'structure']);
    expect(ahead.failures).toEqual([]);
  });
});

describe('the warnings of a part computed ahead', () => {
  const WARNS_WHEN_HEARD = `process.on('newListener', (name) => {
  if (name === 'warning') process.emitWarning('jscpd fell back');
});
`;

  it('are given by the run, since its process has no output', () => {
    const emitted = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);
    const root = project({ [RULES_FILE]: RULES, 'warns.mjs': WARNS_WHEN_HEARD });
    const request = requestFor(root);
    const preload = pathToFileURL(path.join(root, 'warns.mjs')).href;
    const environment = { ...process.env, NODE_OPTIONS: `--import=${preload}` };

    startReuseAhead(request, (folder) => launchReuseProcess(folder, environment));

    expect(takeReuseAhead(request)).toEqual(computeReusePart(request));
    expect(emitted.mock.calls).toEqual([['jscpd fell back']]);
    emitted.mockRestore();
  });
});

function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

describe.skipIf(process.platform === 'win32')('a run whose process group is killed', () => {
  const COMPUTES_LONG = `import { writeFileSync } from 'node:fs';
if (process.argv.at(-1) === 'compute') {
  writeFileSync(new URL('compute.pid', import.meta.url), String(process.pid));
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 25_000);
}
`;
  const RUN = `import { writeFileSync } from 'node:fs';
const { launchReuseProcess, startReuseAhead } = await import(process.argv[1]);
startReuseAhead(process.argv[2], (folder) => {
  writeFileSync(process.argv[3], folder);
  const preload = process.argv[4];
  return launchReuseProcess(folder, { ...process.env, NODE_OPTIONS: '--import=' + preload });
});
setInterval(() => undefined, 1000);
`;

  it('leaves neither the computing process nor its folder behind', async () => {
    const root = project({ [RULES_FILE]: RULES, 'long.mjs': COMPUTES_LONG });
    const folderFile = path.join(root, 'folder.txt');
    const run = spawn(
      process.execPath,
      [
        '--input-type=module',
        '-e',
        RUN,
        new URL('reuse-ahead.mts', import.meta.url).href,
        requestFor(root),
        folderFile,
        pathToFileURL(path.join(root, 'long.mjs')).href,
      ],
      { detached: true, stdio: 'ignore' },
    );
    const pidFile = path.join(root, 'compute.pid');
    await vi.waitFor(
      () => {
        expect(existsSync(pidFile)).toBe(true);
      },
      { timeout: 20_000, interval: 50 },
    );
    const compute = Number(readFileSync(pidFile, 'utf8'));
    const folder = readFileSync(folderFile, 'utf8');
    expect([isAlive(compute), existsSync(folder)]).toEqual([true, true]);

    process.kill(-Number(run.pid), 'SIGKILL');

    await vi.waitFor(
      () => {
        expect([isAlive(compute), existsSync(folder)]).toEqual([false, false]);
      },
      { timeout: 10_000, interval: 100 },
    );
  });
});

describe('whether a run starts the reuse child', () => {
  const projects = [
    { sourceRoots: [JAVA_ROOT, 'src/missing'], kotlinSourceRoots: ['src/main/kotlin'] },
  ];

  it('counts the Java and Kotlin sources of every root up to the limit', () => {
    const root = project({
      [RULES_FILE]: RULES,
      'src/main/kotlin/shop/Copy.kt': 'class Copy\n',
      'src/main/kotlin/shop/notes.txt': 'not a source\n',
    });

    expect([1, 2, 3].map((enough) => hasManySources(root, projects, enough))).toEqual([
      true,
      true,
      false,
    ]);
  });

  it('leaves a small project to the in-process computation', () => {
    expect(hasManySources(reuseProject(), SINGLE_PROJECT)).toBe(false);
  });
});

function appModule(root: string): MavenModule {
  return mavenModule({
    coordinates: 'shop:app:1',
    basedir: path.join(root, 'app'),
    sourceRoots: [path.join(root, 'app', JAVA_ROOT)],
  });
}

describe('starting the reuse child for a large project', () => {
  it('starts it once the project has many sources and not before', () => {
    const files = Object.fromEntries(
      Array.from({ length: 50 }, (_, index) => [
        `app/${JAVA_ROOT}/shop/Rules${String(index)}.java`,
        RULES,
      ]),
    );
    const root = project(files);
    const module = appModule(root);
    const projects = [{ qualifier: 'app', sourceRoots: [`app/${JAVA_ROOT}`], published: false }];
    const request = reuseRequest(root, { projects, kotlin: false, policy: {} });

    startMavenReuse(root, [module]);

    expect(takeReuseAhead(request)).toEqual(computeReusePart(request));
  });

  it('does not start it for a small project', () => {
    const root = project({ [`app/${RULES_FILE}`]: RULES });
    const projects = [{ qualifier: 'app', sourceRoots: [`app/${JAVA_ROOT}`], published: false }];

    startMavenReuse(root, [appModule(root)]);

    expect(
      takeReuseAhead(reuseRequest(root, { projects, kotlin: false, policy: {} })),
    ).toBeUndefined();
  });
});
