import { spawn, type ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { HOST_MAIN_CLASS } from '../../../config/host-config.mts';

const IDLE_FOREVER = 'setTimeout(() => {}, 600000)';

export async function spawnFakeHost(): Promise<ChildProcess> {
  const child = spawn(process.execPath, ['-e', IDLE_FOREVER, HOST_MAIN_CLASS], { stdio: 'ignore' });
  await once(child, 'spawn');
  return child;
}

export function pidOf(child: ChildProcess): number {
  return child.pid ?? 0;
}
