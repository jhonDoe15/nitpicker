import type { SpawnSyncReturns } from 'node:child_process';
import { chmodSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import type { EngineStart } from '../../../../../../shared/engine/engine-run.mts';
import { compileDesignProgram, runDesignProgram } from '../../producer/design-program.mts';
import { engineAnswer } from '../../../../../../shared/engine/model/engine-facts.mts';
import { fieldOf, listOf } from '../../../../../../shared/values/readers.mts';

function designTypes(
  request: Parameters<typeof engineAnswer>[1],
  hooks: Parameters<typeof engineAnswer>[2] = {},
): { modules: readonly unknown[]; types: readonly unknown[] } | undefined {
  const facts = engineAnswer(['java-design-facts'], request, hooks).value;
  return facts === undefined
    ? undefined
    : { modules: listOf(fieldOf(facts, 'modules')), types: listOf(fieldOf(facts, 'types')) };
}

type Launch = { readonly command: string; readonly tokens: string[] };

function spawned(fields: {
  status?: number;
  stdout?: string;
  stderr?: string;
  error?: Error;
}): SpawnSyncReturns<string> {
  return {
    pid: 0,
    output: [],
    signal: null,
    status: fields.status ?? null,
    stdout: fields.stdout ?? '',
    stderr: fields.stderr ?? '',
    ...(fields.error === undefined ? {} : { error: fields.error }),
  };
}

const VERSION = spawned({ status: 0, stderr: 'openjdk version "21"' });
const work: string[] = [];

function folder() {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-design-program-'));
  work.push(root);
  return root;
}

function sources() {
  const root = folder();
  const source = path.join(root, 'Tool.java');
  writeFileSync(source, 'class Tool {}\n');
  return [source];
}

function fakeSpawn(run: () => SpawnSyncReturns<string>) {
  const launches: Launch[] = [];
  function spawn(command: string, args: readonly string[]): SpawnSyncReturns<string> {
    if (args[0] === '-version') {
      return VERSION;
    }
    const tokens = readFileSync((args[0] ?? '').slice(1), 'utf8').split('\n');
    launches.push({ command: path.basename(command), tokens });
    return run();
  }
  return { launches, spawn };
}

afterEach(() => {
  for (const root of work.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('the design facts program', () => {
  it('asks for a JDK when javac cannot be started', () => {
    const spawn = () => spawned({ error: new Error('spawn javac ENOENT') });

    expect(() => compileDesignProgram({ sources: sources(), cache: folder(), spawn })).toThrow(
      new Error(
        'DesignFacts needs a JDK, but javac could not run: spawn javac ENOENT. Set JAVA_HOME to a JDK',
      ),
    );
  });

  it('reports a javac failure and leaves nothing in the cache', () => {
    const cache = folder();
    const { spawn } = fakeSpawn(() => spawned({ status: 1, stderr: 'Tool.java:1: error' }));

    expect(() => compileDesignProgram({ sources: sources(), cache, spawn })).toThrow(
      new Error('DesignFacts failed with exit code 1: Tool.java:1: error'),
    );
    expect(readdirSync(cache)).toEqual([]);
  });

  it('compiles once and reuses the cached classes for the same sources and JDK', () => {
    const cache = folder();
    const files = sources();
    const { launches, spawn } = fakeSpawn(() => spawned({ status: 0 }));

    const first = compileDesignProgram({ sources: files, cache, spawn });
    const second = compileDesignProgram({ sources: files, cache, spawn });

    expect([second, readdirSync(cache), launches.map(({ command }) => command)]).toEqual([
      first,
      [path.basename(first)],
      ['javac'],
    ]);
  });

  it('compiles the program for Java 21, so a newer javac still builds classes an older JDK runs', () => {
    const { launches, spawn } = fakeSpawn(() => spawned({ status: 0 }));

    compileDesignProgram({ sources: sources(), cache: folder(), spawn });

    expect(launches.map(({ tokens }) => tokens.slice(0, 2))).toEqual([['"--release"', '"21"']]);
  });

  it('starts the program on the JDK the sources compile with when the build names one', () => {
    const commands: string[] = [];
    const spawn = (command: string) => {
      commands.push(command);
      return spawned({ status: 0 });
    };

    runDesignProgram({
      classes: '/classes',
      projectRoot: folder(),
      fileList: '/files.txt',
      output: '/out.json',
      java: '/jdk25/bin/java',
      spawn,
    });

    expect(commands).toEqual(['/jdk25/bin/java']);
  });

  it('starts the program with a larger thread stack for deeply nested sources', () => {
    const { launches, spawn } = fakeSpawn(() => spawned({ status: 0 }));

    runDesignProgram({
      classes: '/classes',
      projectRoot: folder(),
      fileList: '/files.txt',
      output: '/out.json',
      java: undefined,
      spawn,
    });

    expect(launches.map(({ tokens }) => tokens.slice(0, 4))).toEqual([
      ['"-Xss32m"', '"-cp"', '"/classes"', '"nitpicker.designfacts.DesignFacts"'],
    ]);
  });
});

describe('the design facts of the engine', () => {
  function engineSetup() {
    const root = folder();
    const binary = path.join(root, 'nitpicker-engine');
    writeFileSync(binary, '');
    return { root, environment: { NITPICKER_ENGINE: binary } };
  }

  it('asks the engine for the types of the listed files and keeps only modules and types', () => {
    const { root, environment } = engineSetup();
    const calls: { argumentList: readonly string[]; listed: string }[] = [];
    const run: EngineStart = (argumentList) => {
      calls.push({ argumentList, listed: readFileSync(String(argumentList[6]), 'utf8') });
      writeFileSync(
        String(argumentList[2]),
        '{"schemaVersion":1,"command":"java-design-facts","handBacks":[],"modules":[{"file":"A.java","role":"production"}],"types":[{"id":"A.java#A"}]}\n',
      );
      return { status: 0, stdout: '', stderr: '' };
    };

    const facts = designTypes(
      { projectRoot: root, files: ['A.java', 'B.java'], environment },
      { run },
    );

    expect(facts).toEqual({
      modules: [{ file: 'A.java', role: 'production' }],
      types: [{ id: 'A.java#A' }],
    });
    expect(calls).toHaveLength(1);
    expect(calls[0]?.listed).toBe('A.java\nB.java\n');
    expect(calls[0]?.argumentList.filter((_, index) => index !== 2 && index !== 6)).toEqual([
      'java-design-facts',
      '--out',
      '--project',
      root,
      '--files',
    ]);
  });

  it('gives nothing when the engine is off or missing, without starting it', () => {
    const { root } = engineSetup();
    const run: EngineStart = () => {
      throw new Error('the engine must not start');
    };

    expect(
      designTypes(
        { projectRoot: root, files: ['A.java'], environment: { NITPICKER_ENGINE: 'off' } },
        { run },
      ),
    ).toBe(undefined);
    expect(
      designTypes(
        {
          projectRoot: root,
          files: ['A.java'],
          environment: { NITPICKER_ENGINE: path.join(root, 'none') },
        },
        { run },
      ),
    ).toBe(undefined);
  });

  it('gives nothing when the engine hands the project back with status 3', () => {
    const { root, environment } = engineSetup();
    const run: EngineStart = () => ({ status: 3, stdout: '', stderr: 'could not parse' });

    expect(designTypes({ projectRoot: root, files: ['A.java'], environment }, { run })).toBe(
      undefined,
    );
  });

  it('gives nothing when the engine writes an unreadable result', () => {
    const { root, environment } = engineSetup();
    const run: EngineStart = (argumentList) => {
      writeFileSync(String(argumentList[2]), '{not json');
      return { status: 0, stdout: '', stderr: '' };
    };

    expect(designTypes({ projectRoot: root, files: ['A.java'], environment }, { run })).toBe(
      undefined,
    );
  });

  it('starts no engine by itself when it is off', () => {
    const { root } = engineSetup();

    expect(
      designTypes({
        projectRoot: root,
        files: ['A.java'],
        environment: { NITPICKER_ENGINE: 'off' },
      }),
    ).toBe(undefined);
  });

  it('starts the engine binary itself when no hook replaces it', () => {
    const { root } = engineSetup();
    const binary = path.join(root, 'script-engine');
    writeFileSync(
      binary,
      '#!/bin/sh\nprintf \'{"schemaVersion":1,"modules":[],"types":[{"id":"B"}]}\' > "$3"\n',
    );
    chmodSync(binary, 0o755);

    expect(
      designTypes({
        projectRoot: root,
        files: ['A.java'],
        environment: { NITPICKER_ENGINE: binary },
      }),
    ).toEqual({ modules: [], types: [{ id: 'B' }] });
  });
});
