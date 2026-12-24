import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { noteEngineNotice } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { nativeCompilerPath } from '../../../typed-engine/compiler-binary.mts';
import { tsgolintBinary } from '../../oxlint-process.mts';
import { STAGE_DIRECTORY } from '../../stage/oxlint-stage.mts';
import { collectorSettings } from '../collector-settings.mts';
import { typedLinterOf } from './typed-linter-setting.mts';

const LINTER_VARIABLE = 'OXLINT_TSGOLINT_PATH';
const LAUNCHER = 'tsrs-lint';
const OWNER_EXECUTABLE = 0o700;
const TIMED_OUT = 'ETIMEDOUT';

type StagedPass = { readonly stage: string; readonly environment: Environment };

type Lint<Report> = (environment: Environment) => Promise<Report>;

export function launcherScript(compiler: string): string {
  return `#!/bin/sh\nexec '${compiler.replaceAll("'", `'\\''`)}' --lint "$@"\n`;
}

/** The tsrs executable that lints, or why tsgolint has to. Windows cannot start the launcher script. */
export function tsrsForLint(
  environment: Environment,
  platform: string = process.platform,
): { readonly file: string } | { readonly missing: string } {
  if (platform === 'win32') {
    return { missing: 'the linter inside tsrs cannot start on Windows' };
  }
  const file = nativeCompilerPath({ compiler: 'tsrs', environment });
  return file === undefined ? { missing: 'no tsrs build is installed' } : { file };
}

function writtenLauncher(stage: string, compiler: string): string {
  const launcher = path.join(stage, STAGE_DIRECTORY, LAUNCHER);
  writeFileSync(launcher, launcherScript(compiler), { mode: OWNER_EXECUTABLE });
  return launcher;
}

function reasonOf(error: unknown): string {
  const [first = ''] = String(fieldOf(error, 'message')).split('\n');
  return first;
}

function timedOut(error: unknown): boolean {
  return fieldOf(fieldOf(error, 'cause'), 'code') === TIMED_OUT;
}

function noteTsgolintRan(reason: string): void {
  noteEngineNotice({
    step: 'typed-linter',
    tool: 'eslint-lint',
    label: 'tsgolint',
    unchecked: 'The type-aware lint rules',
    reason,
    failed: false,
    ranInstead: true,
  });
}

function lintWithTsgolint<Report>(environment: Environment, lint: Lint<Report>): Promise<Report> {
  return lint({ [LINTER_VARIABLE]: tsgolintBinary(), ...collectorSettings(environment) });
}

/**
 * Runs the type-aware pass with the linter the config names: tsgolint, or the one inside tsrs. When that one
 * cannot start or fails, tsgolint runs. A failure both linters share, such as a rejected rule option, is not
 * tsrs's own, so only a pass that tsgolint completes is noted.
 */
export async function withTypedLinter<Report>(
  { stage, environment }: StagedPass,
  lint: Lint<Report>,
): Promise<Report> {
  if (typedLinterOf(readHeadPolicyFile(environment)) !== 'tsrs') {
    return lintWithTsgolint(environment, lint);
  }
  const tsrs = tsrsForLint(environment);
  if ('missing' in tsrs) {
    noteTsgolintRan(tsrs.missing);
    return lintWithTsgolint(environment, lint);
  }
  try {
    const launcher = writtenLauncher(stage, tsrs.file);
    return await lint({ [LINTER_VARIABLE]: launcher, TSRS_FAST: '0' });
  } catch (error) {
    if (timedOut(error)) {
      throw error;
    }
    const report = await lintWithTsgolint(environment, lint);
    noteTsgolintRan(`the linter inside tsrs failed: ${reasonOf(error)}`);
    return report;
  }
}
