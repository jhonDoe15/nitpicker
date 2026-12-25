import type { ExecuteFixCommand } from '../../../../core/fix/tool-steps/commands/fix-command.mts';
import { isUtf8 } from 'node:buffer';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { fixSpawn } from '../../../../core/fix/tool-steps/commands/fix-command.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { runJava } from '../../maven/maven-command.mts';
import type { SpawnResult } from '../../adapters/typed/java-values.mts';
import type { Tools } from '../tools/tool-classpath.mts';

export type FormatterPlan = {
  readonly label: string;
  readonly operation: string;
  readonly tools: Tools;
};
type FormatterJar = {
  readonly operation: string;
  readonly tool: string;
  readonly java?: string;
  readonly classpath: readonly string[] | undefined;
  readonly mainClass: string;
  readonly jvmArgs?: readonly string[];
  readonly args: readonly string[];
  readonly cwd: string;
  readonly acceptedStatuses: readonly number[];
  readonly executeFixCommand: ExecuteFixCommand;
};

export function withWorkspace<T>(use: (directory: string) => T): T {
  const directory = trackTemporaryPath(mkdtempSync(path.join(tmpdir(), 'nitpicker-fix-')));
  try {
    return use(directory);
  } finally {
    rmSync(directory, { recursive: true, force: true });
    untrackTemporaryPath(directory);
  }
}

export function writeWorkspaceFile(
  root: string,
  relative: string,
  content: string | Uint8Array,
): string {
  const target = containedPath(root, relative);
  mkdirSync(path.dirname(target), { recursive: true });
  writeFileSync(target, content);
  return target;
}

export function readWorkspaceFile(root: string, relative: string): string {
  const bytes = readFileSync(containedPath(root, relative));
  if (!isUtf8(bytes)) {
    throw new Error(`The formatter wrote ${relative} in an encoding other than UTF-8`);
  }
  return bytes.toString('utf8');
}

export function runFormatterJar({
  operation,
  tool,
  java,
  classpath,
  mainClass,
  jvmArgs = [],
  args,
  cwd,
  acceptedStatuses,
  executeFixCommand,
}: FormatterJar): SpawnResult {
  return runJava({
    ...(java === undefined ? {} : { java }),
    tool,
    classpath,
    mainClass,
    jvmArgs,
    args,
    cwd,
    accept: (result) => acceptedStatuses.some((status) => result.status === status),
    spawn: fixSpawn({ operation, acceptedStatuses, executeFixCommand }),
  });
}
