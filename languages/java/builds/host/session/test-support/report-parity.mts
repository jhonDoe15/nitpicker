import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { sortedKeys } from '../../../../../../shared/messages/advice/finding-advice.mts';

const VOLATILE = /(?:^|\/)(?:test-results|nitpicker-lint|work)(?:\/|$)/u;
const JVM_NOTICE = /^(?:NOTE: )?Picked up /u;
const WORK_DIRECTORY = /\/tmp\/nitpicker-maven-\w+/gu;
const SECONDS = /in \d+(?:\.\d+)?s/gu;
const TIMESTAMP = /timestamp="[^"]*"/gu;
const BUILD_STAMP = /"stamp":"[0-9a-f-]{36}"/gu;
const FRAME_LOADER = /(?<=\bat )\w+\/\/(?=[\w.$<>]+\()/gu;

function withoutNotices(text: string): string {
  return text
    .split('\n')
    .filter((line) => !JVM_NOTICE.test(line))
    .join('\n');
}

function canonicalValue(key: string, value: unknown): unknown {
  return typeof value === 'string' ? withoutNotices(value) : sortedKeys(key, value);
}

function normalized(text: string, root: string, name: string): string {
  const canonical = name.endsWith('.json')
    ? JSON.stringify(JSON.parse(text), canonicalValue)
    : text;
  return withoutNotices(canonical)
    .replaceAll(root, '<root>')
    .replaceAll(WORK_DIRECTORY, '<work>')
    .replaceAll(SECONDS, 'in <seconds>')
    .replaceAll(TIMESTAMP, 'timestamp="<time>"')
    .replaceAll(BUILD_STAMP, '"stamp":"<stamp>"')
    .replaceAll(FRAME_LOADER, '');
}

export function reportsUnder(directory: string, root: string): Record<string, string> {
  const found: Record<string, string> = {};
  for (const file of readdirSync(directory, { recursive: true, withFileTypes: true })) {
    const full = path.join(file.parentPath, file.name);
    const key = path.relative(root, full).replaceAll('\\', '/');
    if (file.isFile() && !VOLATILE.test(key)) {
      found[key] = normalized(readFileSync(full, 'utf8'), root, file.name);
    }
  }
  return found;
}

export function hostedEvery(
  trace: readonly string[],
  tools: readonly string[],
  modules: number,
): boolean[] {
  return tools.map((tool) => trace.filter((line) => line === `hosted ${tool}`).length >= modules);
}

export function otherOutcomes(trace: readonly string[]): string[] {
  return trace.filter((line) => line !== '' && !line.startsWith('hosted '));
}
