import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { runModuleEffects } from '../parallel/module-tasks.mts';

const projectWith = useTempProjects('nitpicker-module-checks-');

const UNAVAILABLE =
  'The effects engine needs JDK 17 or newer to run, and java is JDK 8. nitpicker found no JDK 17 or newer in ' +
  'JAVA_HOME, the JAVA_HOME_<N>_X64 variables, ~/.m2/toolchains.xml, SDKMAN, /usr/lib/jvm or ' +
  '/Library/Java/JavaVirtualMachines. Install one there; the project keeps compiling for its own release; ' +
  'its rules did not run';

const oldJava: JavaSpawn = () => spawnResult({ status: 0, stderr: 'openjdk version "8.0.1"' });

function moduleIn(root: string) {
  const reportDir = path.join(root, 'target', 'nitpicker');
  mkdirSync(reportDir, { recursive: true });
  return {
    module: { basedir: root, outputDirectory: path.join(root, 'target', 'classes') },
    reportDir,
    tools: { effects: [] },
    pinned: { asm: '9.9' },
    classpaths: { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] },
    environment: {},
    spawn: oldJava,
    effectsOptions: ['a=1'],
  };
}

describe('runModuleEffects', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('runs the effects rules of a module unless the engine ran them', () => {
    const root = projectWith({});
    const options = moduleIn(root);
    const report = path.join(options.reportDir, 'effects.json');
    vi.stubEnv('JAVA_HOME', '');

    runModuleEffects({ ...options, effectsOnEngine: true });
    expect(existsSync(report)).toBe(false);

    runModuleEffects({ ...options, effectsOnEngine: false });
    expect(readFileSync(report, 'utf8')).toBe(`${JSON.stringify({ unavailable: UNAVAILABLE })}\n`);
  });
});
