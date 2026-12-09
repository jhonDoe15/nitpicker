import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { removeQuietly } from '../cleanup/remove-quietly.mts';
import { writeLines } from '../../../../shared/filesystem.mts';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { runJava } from '../../maven/programs/java-command.mts';
import { compiledProgram, programSources } from '../../maven/programs/helper-programs.mts';
import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';

export type AsmPassRun = {
  readonly lines: readonly string[];
  readonly output: string;
  readonly java: string;
  readonly libraries: readonly string[];
  readonly asm: string;
  readonly cwd: string;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly environment: JavaEnvironment;
};

export const EFFECTS_TOOL = 'The effects engine';
export const EFFECTS_RELEASE = 17;
const EFFECTS_DIRECTORY = path.join(GRADLE_DIRECTORY, 'effects');
const NAME = 'effects';

function passClasses({
  libraries,
  asm,
  cwd,
  spawn,
  timeoutMs,
  java,
  environment,
}: AsmPassRun): string {
  return compiledProgram({
    tool: EFFECTS_TOOL,
    name: NAME,
    sources: programSources(EFFECTS_DIRECTORY, { recursive: true }),
    version: asm,
    root: EFFECTS_DIRECTORY,
    release: EFFECTS_RELEASE,
    libraries,
    cwd,
    spawn,
    timeoutMs,
    java,
    environment,
  });
}

/** Runs the ASM pass (`nitpicker.effects.Effects`) for one module and writes its `effects.json`. */
export function runAsmPass(run: AsmPassRun): void {
  const classes = passClasses(run);
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-effects-'));
  try {
    const input = path.join(work, 'effects-input.txt');
    writeLines(input, run.lines, (line) => line);
    runJava({
      tool: EFFECTS_TOOL,
      classpath: [classes, ...run.libraries],
      java: run.java,
      mainClass: 'nitpicker.effects.Effects',
      args: [run.output, input],
      cwd: run.cwd,
      spawn: run.spawn,
      timeoutMs: run.timeoutMs,
      accept: (result) => result.status === 0,
    });
  } finally {
    removeQuietly(work);
  }
}
