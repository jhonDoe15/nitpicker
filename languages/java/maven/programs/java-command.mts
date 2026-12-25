import type { SpawnResult } from '../../adapters/typed/java-values.mts';
import { hostedSpawnFor } from '../../builds/host/client/host-client.mts';
import { type JavaRunRequest, runJava as runJavaCommand } from '../maven-command.mts';

export type JavaRun = JavaRunRequest;

export function runJava(options: JavaRun): SpawnResult {
  return runJavaCommand({ ...options, spawn: options.spawn ?? hostedSpawnFor(options) });
}
