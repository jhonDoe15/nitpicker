import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { listOf, parseJson } from '../../../../shared/values/readers.mts';

const SPANS_SCRIPT = fileURLToPath(new URL('../../metrics/function_spans.py', import.meta.url));
const TIME_LIMIT_MS = 60_000;
const MAX_OUTPUT_BYTES = 2 ** 30;

export function pythonCommand(platform: NodeJS.Platform): string {
  return platform === 'win32' ? 'python' : 'python3';
}

export function pythonSpans(request: {
  readonly root: string;
  readonly files: readonly string[];
}): readonly unknown[] {
  const { stdout } = spawnSync(pythonCommand(process.platform), ['-E', '-B', SPANS_SCRIPT], {
    input: JSON.stringify({ root: request.root, files: request.files }),
    encoding: 'utf8',
    timeout: TIME_LIMIT_MS,
    maxBuffer: MAX_OUTPUT_BYTES,
  });
  return listOf(parseJson(stdout));
}
