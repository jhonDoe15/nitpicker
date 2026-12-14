import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { javaCommand } from '../../../maven/maven-command.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import { filesEndingWith } from '../../../../../shared/filesystem.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';

const javaBinary: (name: string) => string = javaCommand;

const SAMPLES = path.resolve(import.meta.dirname, '../../fixtures/effects-samples');
const PROCESS_TIMEOUT_MS = 120_000;
const JAVA_SOURCE = '.java';

function javac(classpath: string, output: string, files: readonly string[]): string {
  mkdirSync(output, { recursive: true });
  const result = spawnSync(
    javaBinary('javac'),
    ['-g', '-proc:none', '-nowarn', '-cp', classpath, '-d', output, ...files],
    { encoding: 'utf8', timeout: PROCESS_TIMEOUT_MS },
  );
  if (result.status !== 0) {
    throw new Error(`javac failed: ${result.stderr || result.stdout}`);
  }
  return output;
}

/**
 * Compiles the samples with `javac -g` and runs the engine's effects analysis on them as one module
 * (`effects --input`), the JDK being the one `JAVA_HOME` names. Needs an engine binary.
 */
export function runEngineOnSamples(): { work: string; report: unknown } {
  const binary = findEngine(process.env);
  if (binary === undefined) {
    throw new Error(
      'The effects samples need an engine binary (engine/target/release or engine/bin)',
    );
  }
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-effects-samples-'));
  const stubs = javac(
    '',
    path.join(work, 'stubs'),
    filesEndingWith([path.join(SAMPLES, 'stubs')], JAVA_SOURCE),
  );
  const library = javac(
    stubs,
    path.join(work, 'library'),
    filesEndingWith([path.join(SAMPLES, 'library')], JAVA_SOURCE),
  );
  const classes = javac(
    [stubs, library].join(path.delimiter),
    path.join(work, 'classes'),
    filesEndingWith([path.join(SAMPLES, 'samples')], JAVA_SOURCE),
  );
  const input = path.join(work, 'input.txt');
  const output = path.join(work, 'effects.json');
  writeFileSync(
    input,
    `main ${classes}\nclasspath ${stubs}\nclasspath ${library}\ndependency ${library}\nresources ${path.join(SAMPLES, 'resources')}\n`,
  );
  const run = runEngineSync(['effects', '--input', input, '--output', output], {
    binary,
    cwd: work,
    timeoutMs: PROCESS_TIMEOUT_MS,
    environment: process.env,
  });
  if (run.status !== 0) {
    throw new Error(`The engine failed on the effects samples: ${run.stderr || run.stdout}`);
  }
  return { work, report: parseJson(readFileSync(output, 'utf8')) };
}
