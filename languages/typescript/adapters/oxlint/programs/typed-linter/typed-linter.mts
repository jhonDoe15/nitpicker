import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { noteEngineNotice } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { readHeadPolicyFile } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf, messageOf } from '../../../../../../shared/values/readers.mts';
import { tsgolintBinary } from '../../oxlint-process.mts';
import { STAGE_DIRECTORY } from '../../stage/oxlint-stage.mts';
import { collectorSettings } from '../collector-settings.mts';
import { typedLinterOf } from './typed-linter-choice.mts';

const LINTER_VARIABLE = 'OXLINT_TSGOLINT_PATH';
const LAUNCHER = 'tsrs-lint';
const OWNER_EXECUTABLE = 0o700;
const TSGOLINT_HINT =
  'The type-aware rules ran in the linter inside tsrs. To run them in tsgolint, take ' +
  '"typedLinter": "tsrs" out of "tools.eslint" in nitpicker.config.json.';

type StagedPass = { readonly stage: string; readonly environment: Environment };

type Lint<Report> = (environment: Environment) => Promise<Report>;

export function launcherScript(compiler: string): string {
  return `#!/bin/sh\nexec '${compiler.replaceAll("'", `'\\''`)}' --lint "$@"\n`;
}

function writtenLauncher(stage: string, compiler: string): string {
  const launcher = path.join(stage, STAGE_DIRECTORY, LAUNCHER);
  if (!existsSync(launcher)) {
    writeFileSync(launcher, launcherScript(compiler), { mode: OWNER_EXECUTABLE });
  }
  return launcher;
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

/**
 * Runs the type-aware pass with the linter of the run. A pass that fails in the linter inside tsrs is an error,
 * not a reason to run tsgolint: the two differ in a few findings, so a stand-in's result would be compared with
 * those of tsrs later on.
 */
export async function withTypedLinter<Report>(
  { stage, environment }: StagedPass,
  lint: Lint<Report>,
): Promise<Report> {
  const linter = typedLinterOf(readHeadPolicyFile(environment), environment);
  if (linter.name === 'tsgolint') {
    if (linter.insteadOfTsrs !== undefined) {
      noteTsgolintRan(linter.insteadOfTsrs);
    }
    return lint({ [LINTER_VARIABLE]: tsgolintBinary(), ...collectorSettings(environment) });
  }
  const launcher = writtenLauncher(stage, linter.file);
  try {
    return await lint({ [LINTER_VARIABLE]: launcher, TSRS_FAST: '0' });
  } catch (error) {
    throw new Error(`${messageOf(error)}\n${TSGOLINT_HINT}`, { cause: fieldOf(error, 'cause') });
  }
}
