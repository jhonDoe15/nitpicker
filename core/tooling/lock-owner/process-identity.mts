import { readFileSync, readlinkSync } from 'node:fs';
import { attempt } from '../../../shared/values/attempt/attempt.mts';

const BOOT_ID = '/proc/sys/kernel/random/boot_id';
const START_TIME_AFTER_NAME = 19;

/**
 * What tells a process from a later one with the same id: the boot it runs in and its start time.
 * `undefined` where `/proc` does not say, which leaves the id alone to decide.
 */
export function processIdentity(
  pid: number,
  read: (file: string) => string = (file) => readFileSync(file, 'utf8'),
): string | undefined {
  const found = attempt(() => {
    const stat = read(`/proc/${String(pid)}/stat`);
    const fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
    return { boot: read(BOOT_ID).trim(), started: fields[START_TIME_AFTER_NAME] };
  });
  if (!found.ok || found.value.started === undefined) {
    return undefined;
  }
  return `${found.value.boot}:${found.value.started}`;
}

/** Where process ids are counted: an id means nothing to a process of another namespace. */
export function processNamespace(
  read: (link: string) => string = (link) => readlinkSync(link),
): string | undefined {
  const found = attempt(() => read('/proc/self/ns/pid'));
  return found.ok ? found.value : undefined;
}
