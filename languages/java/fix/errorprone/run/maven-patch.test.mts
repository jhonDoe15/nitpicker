import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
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

function effectivePom(root: string): string {
  const modules = MODULES.map((name) => `<module>${name}</module>`).join('');
  const projects = MODULES.map(
    (name) =>
      `<project><groupId>demo</groupId><artifactId>${name}</artifactId><build><directory>${root}/${name}/target</directory></build></project>`,
  );
  return `<projects><project><groupId>demo</groupId><artifactId>all</artifactId><packaging>pom</packaging><modules>${modules}</modules></project>${projects.join('')}</projects>`;
}

function buildsOf(answer: (args: readonly string[]) => Reply): {
  readonly builds: (readonly string[])[];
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
  const builds: (readonly string[])[] = [];
  function executeFixCommand(invocation: FakeInvocation): Reply {
    const { args } = invocation;
    const output = optionOf(args, '-Doutput=');
    if (output !== undefined) {
      writeFileSync(output, effectivePom(projectRoot));
      return OK;
    }
    if (!args.includes('test-compile')) {
      return tools.executeFixCommand(invocation);
    }
    builds.push(args);
    const lists = path.dirname(path.dirname(optionOf(args, '-DoutputFile=') ?? ''));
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
      environment: { NITPICKER_MAVEN: 'fake-mvn' },
      executeFixCommand,
      work,
      flags: [],
      checks: ['MissingOverride'],
    });
  };
  return { builds, run };
}

function optionAfter(args: readonly string[], name: string): string | undefined {
  const at = args.indexOf(name);
  return at < 0 ? undefined : args[at + 1];
}

describe('runMavenPatch on a project with two modules', () => {
  it('compiles the modules in parallel', () => {
    const { builds, run } = buildsOf(() => OK);

    run();

    expect(builds.map((args) => optionAfter(args, '--threads'))).toEqual(['2']);
  });

  it('compiles them again in order when the parallel build fails', () => {
    const { builds, run } = buildsOf((args) =>
      args.includes('--threads') ? { status: 1, stdout: '', stderr: 'two modules wrote it' } : OK,
    );

    run();

    expect(builds.map((args) => optionAfter(args, '--threads'))).toEqual(['2', undefined]);
  });
});
