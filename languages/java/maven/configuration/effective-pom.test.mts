import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, expect, it, vi } from 'vitest';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { resolveToolSet } from '../maven-tools.mts';
import { readEffectivePom } from './effective-pom.mts';

const roots: string[] = [];

function temporary(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-effective-pom-'));
  roots.push(root);
  return root;
}

function recordingMaven(written: (args: readonly string[]) => string) {
  return vi.fn<JavaSpawn>((_command, args) => {
    writeFileSync(written(args), import.meta.filename);
    return { pid: 0, output: [], stdout: '', stderr: '', status: 0, signal: null };
  });
}

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

it('reads the effective POM in a Maven that uses the fast compiler alone', () => {
  vi.stubEnv('MAVEN_OPTS', '-Xmx1g');
  const work = temporary();
  const spawn = recordingMaven(() => path.join(work, 'effective-pom.xml'));

  expect(readEffectivePom({ projectRoot: work, maven: 'mvn', work, spawn })).toBe(
    import.meta.filename,
  );
  expect(spawn.mock.calls[0]?.[2].env?.['MAVEN_OPTS']).toBe(
    '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m -Xmx1g',
  );
});

it('resolves the jars of the tools in a Maven that uses the fast compiler alone', () => {
  vi.stubEnv('MAVEN_OPTS', '');
  const work = temporary();
  const spawn = recordingMaven((args) => {
    const pom = args[args.indexOf('--file') + 1] ?? '';
    return path.join(path.dirname(pom), 'pmd', 'classpath.txt');
  });
  const tools = { pmd: ['net.sourceforge.pmd:pmd-java:7.16.0'] };
  const environment = { XDG_CACHE_HOME: work };

  resolveToolSet({ projectRoot: work, maven: 'mvn', tools, spawn, environment });

  expect(spawn.mock.calls[0]?.[2].env?.['MAVEN_OPTS']).toBe(
    '-XX:TieredStopAtLevel=1 -XX:ReservedCodeCacheSize=240m',
  );
});
