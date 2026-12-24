import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const GENERATOR = new URL('gen-rules.mjs', import.meta.url);
const EMIT = new URL('../typescript/emit.mjs', import.meta.url);
const BUILD_TIMEOUT_MS = 10 * 60 * 1000;
const STRIPS_TYPES = typeof process.features.typescript === 'string';

function runs(script: URL, options: readonly string[]): boolean {
  const { status } = spawnSync(process.execPath, [fileURLToPath(script), ...options], {
    stdio: 'inherit',
    timeout: BUILD_TIMEOUT_MS,
  });
  return status === 0;
}

export function prepareReference({
  run,
  stripsTypes,
}: {
  readonly run: (script: URL, options: readonly string[]) => boolean;
  readonly stripsTypes: boolean;
}): (() => void) | undefined {
  function cleanEmitted(): void {
    run(EMIT, ['--clean']);
  }
  if (!(stripsTypes || run(EMIT, []))) {
    throw new Error('Emitting the TypeScript modules failed: run node scripts/typescript/emit.mjs');
  }
  if (!run(GENERATOR, ['--data'])) {
    if (!stripsTypes) {
      cleanEmitted();
    }
    throw new Error('Building the rule reference data failed: run npm run gen:rules -- --data');
  }
  return stripsTypes ? undefined : cleanEmitted;
}

export function setup(): (() => void) | undefined {
  return prepareReference({ run: runs, stripsTypes: STRIPS_TYPES });
}
