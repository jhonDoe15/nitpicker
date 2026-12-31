import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fakeJvmTools } from '../../test-support/fake-jvm-tools.mts';
import { type FakeInvocation, optionOf, type Reply } from '../../test-support/fake-maven-patch.mts';
import { runMavenPatch } from './maven-patch.mts';

vi.mock(import('../../../maven/parallel/slots/tool-slots.mts'), async (original) => ({
  ...(await original()),
  toolSlots: () => 4,
}));

const OK: Reply = { status: 0, stdout: '', stderr: '' };
const MODULES = ['one', 'two'];
const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function folder(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-patch-'));
  roots.push(root);
  return root;
}

function effectivePom(root: string, parentBuild: string): string {
  const modules = MODULES.map((name) => `<module>${name}</module>`).join('');
  const projects = MODULES.map(
    (name) =>
      `<project><groupId>demo</groupId><artifactId>${name}</artifactId><build><directory>${root}/${name}/target</directory></build></project>`,
  );
  return `<projects><project><groupId>demo</groupId><artifactId>all</artifactId><packaging>pom</packaging>${parentBuild}<modules>${modules}</modules></project>${projects.join('')}</projects>`;
}

type Project = {
  readonly answer?: (args: readonly string[]) => Reply;
  readonly environment?: Readonly<Record<string, string>>;
  readonly parentBuild?: string;
};

function buildsOf({ answer = () => OK, environment = {}, parentBuild = '' }: Project = {}): {
  readonly builds: FakeInvocation[];
  readonly stale: boolean[];
  readonly run: () => void;
} {
  const projectRoot = folder();
  writeFileSync(
    path.join(projectRoot, 'pom.xml'),
    '<project><groupId>demo</groupId><artifactId>all</artifactId></project>',
  );
  for (const name of MODULES) {
    mkdirSync(path.join(projectRoot, name));
    writeFileSync(
      path.join(projectRoot, name, 'pom.xml'),
      `<project><groupId>demo</groupId><artifactId>${name}</artifactId></project>`,
    );
  }
  const tools = fakeJvmTools();
  const builds: FakeInvocation[] = [];
  const stale: boolean[] = [];
  function executeFixCommand(invocation: FakeInvocation): Reply {
    const { args } = invocation;
    const output = optionOf(args, '-Doutput=');
    if (output !== undefined) {
      writeFileSync(output, effectivePom(projectRoot, parentBuild));
      return OK;
    }
    if (!args.includes('test-compile')) {
      return tools.executeFixCommand(invocation);
    }
    const lists = path.dirname(path.dirname(optionOf(args, '-DoutputFile=') ?? ''));
    builds.push(invocation);
    stale.push(existsSync(lists));
    mkdirSync(path.join(lists, 'demo'), { recursive: true });
    for (const name of MODULES) {
      writeFileSync(path.join(lists, 'demo', `${name}.txt`), '\n');
    }
    return answer(args);
  }
  const work = folder();
  const run = () => {
    runMavenPatch({
      projectRoot,
      environment: { NITPICKER_MAVEN: 'fake-mvn', ...environment },
      executeFixCommand,
      work,
      flags: [],
      checks: ['MissingOverride'],
    });
  };
  return { builds, stale, run };
}

function threadsOf(builds: readonly FakeInvocation[]): (string | undefined)[] {
  return builds.map(({ args }) => {
    const at = args.indexOf('--threads');
    return at < 0 ? undefined : args[at + 1];
  });
}

describe('runMavenPatch on a project with two modules', () => {
  it('compiles the modules in parallel, with the flags of a short run', () => {
    const { builds, run } = buildsOf();

    run();

    expect(threadsOf(builds)).toEqual(['2']);
    expect(builds[0]?.environment?.['MAVEN_OPTS']).toContain('-XX:TieredStopAtLevel=1');
  });

  it('compiles them again in order and from new lists when the parallel build fails', () => {
    const { builds, stale, run } = buildsOf({
      answer: (args) =>
        args.includes('--threads') ? { status: 1, stdout: '', stderr: 'two modules wrote it' } : OK,
    });

    run();

    expect(threadsOf(builds)).toEqual(['2', undefined]);
    expect(stale).toEqual([false, false]);
  });

  it('starts no second build after an interrupt', () => {
    const { builds, run } = buildsOf({ answer: () => ({ status: 130, stdout: '', stderr: '' }) });

    expect(run).toThrow('Maven failed');
    expect(builds).toHaveLength(1);
  });

  it.each([
    { reason: 'the environment sets the threads', environment: { MAVEN_ARGS: '-T 1' } },
    {
      reason: 'the parent has an unknown plugin',
      parentBuild:
        '<build><plugins><plugin><groupId>demo</groupId><artifactId>writer</artifactId><executions><execution><phase>compile</phase></execution></executions></plugin></plugins></build>',
    },
  ])('compiles them in order when $reason', ({ environment, parentBuild }) => {
    const { builds, run } = buildsOf({
      ...(environment === undefined ? {} : { environment }),
      ...(parentBuild === undefined ? {} : { parentBuild }),
    });

    run();

    expect(threadsOf(builds)).toEqual([undefined]);
  });
});
