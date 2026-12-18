import { existsSync } from 'node:fs';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import {
  runEngineSync,
  type EngineEnvironment,
  type EngineStart,
} from '../../../../shared/engine/engine-run.mts';
import { requiredSwitchCheck } from '../../../../shared/processes/environment.mts';

const SWITCH = 'NITPICKER_STRUCTURE_ENGINE';
const TIME_LIMIT_MS = 30 * 60 * 1000;
const checkNotRequired = requiredSwitchCheck(SWITCH);

export type PythonStructureRequest = {
  readonly projectRoot: string;
  readonly listing: string;
  readonly structureOut: string;
  readonly classesOut?: string | undefined;
  readonly targetVersion?: string | undefined;
  readonly environment?: EngineEnvironment | undefined;
  readonly run?: EngineStart | undefined;
};

export type PythonImportScanRequest = {
  readonly requestFile: string;
  readonly targetVersion?: string | undefined;
  readonly environment?: EngineEnvironment | undefined;
  readonly run?: EngineStart | undefined;
};

function resolvedEnvironment(environment?: EngineEnvironment): EngineEnvironment {
  return environment ?? engineEnvironment();
}

export function pythonContextEnvironment(overlay?: EngineEnvironment): EngineEnvironment {
  const base = engineEnvironment();
  return overlay === undefined ? base : { ...base, ...overlay };
}

function engineBinary(environment: EngineEnvironment): string | undefined {
  if (environment[SWITCH] === 'off') {
    return undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
  }
  return binary;
}

export function pythonStructureOnEngine({
  projectRoot,
  listing,
  structureOut,
  classesOut,
  targetVersion,
  environment,
  run = (argumentList, options) => runEngineSync(argumentList, options),
}: PythonStructureRequest): boolean {
  const merged = resolvedEnvironment(environment);
  const binary = engineBinary(merged);
  if (binary === undefined) {
    return false;
  }
  const args = [
    'python-structure',
    '--project',
    projectRoot,
    '--files',
    listing,
    '--structure',
    structureOut,
    ...(classesOut === undefined ? [] : ['--classes', classesOut]),
    ...(targetVersion === undefined ? [] : ['--target-version', targetVersion]),
  ];
  const { status, stderr } = run(args, { binary, environment: merged, timeoutMs: TIME_LIMIT_MS });
  const outputsExist =
    existsSync(structureOut) && (classesOut === undefined || existsSync(classesOut));
  if (status !== 0 || !outputsExist) {
    checkNotRequired(
      merged,
      `python-structure ended with status ${String(status)}: ${stderr.trim()}`,
    );
    return false;
  }
  return true;
}

export function pythonImportScanOnEngine({
  requestFile,
  targetVersion,
  environment,
  run = (argumentList, options) => runEngineSync(argumentList, options),
}: PythonImportScanRequest): string | undefined {
  const merged = resolvedEnvironment(environment);
  const binary = engineBinary(merged);
  if (binary === undefined) {
    return undefined;
  }
  const args = [
    'python-import-scan',
    '--request',
    requestFile,
    ...(targetVersion === undefined ? [] : ['--target-version', targetVersion]),
  ];
  const { status, stdout, stderr } = run(args, {
    binary,
    environment: merged,
    timeoutMs: TIME_LIMIT_MS,
  });
  if (status !== 0) {
    checkNotRequired(
      merged,
      `python-import-scan ended with status ${String(status)}: ${stderr.trim()}`,
    );
    return undefined;
  }
  return stdout;
}

export function pythonImportScanStdout(
  context: { readonly env?: EngineEnvironment | undefined; readonly spawn?: unknown },
  requestFile: string,
  run: unknown,
  processRun: unknown,
): string | undefined {
  if (run !== processRun || context.spawn !== undefined) {
    return undefined;
  }
  return pythonImportScanOnEngine({
    requestFile,
    environment: pythonContextEnvironment(context.env),
  });
}
