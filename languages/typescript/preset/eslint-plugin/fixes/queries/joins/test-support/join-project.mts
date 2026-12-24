import { rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll } from 'vitest';
import { ormProject } from '../../../../rules/joins/test-support/orm-stubs.mts';
import type { ProbeSource } from '../../../support/test-support/probe.mts';

export function joinProject(files: Record<string, string> = {}): (code: string) => ProbeSource {
  const root = ormProject(files);
  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });
  let count = 0;
  return (code) => {
    count += 1;
    const filename = path.join(root, `src/case-${String(count)}.ts`);
    writeFileSync(filename, code);
    return { code, filename, root };
  };
}
