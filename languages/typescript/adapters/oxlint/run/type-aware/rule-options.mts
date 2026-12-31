import { mkdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../../shared/values/readers.mts';
import { oxlintCommand, spawnJsonAsync } from '../../oxlint-process.mts';

const OWNER_EXECUTABLE = 0o700;
const RECORDED = 'request.json';
const RECORDER = `#!/bin/sh\ncat > ${RECORDED}\n`;

export type NamedRules = Readonly<Record<string, unknown>>;

type Lint = { readonly environment: Environment; readonly timeoutMs: number | undefined };

function sampleName(index: number): string {
  return `${String(index)}.ts`;
}

function recordedRules(request: unknown): Map<string, string> {
  return new Map(
    listOf(fieldOf(request, 'configs')).flatMap((config) =>
      listOf(fieldOf(config, 'file_paths')).map((file) => [
        path.basename(textOf(file)),
        JSON.stringify(fieldOf(config, 'rules')),
      ]),
    ),
  );
}

/**
 * The rules as oxlint would hand them to its type-aware linter, defaults filled in, one text per rule set. oxlint
 * itself tells: it lints an empty file per rule set with a stand-in for that linter that records the request.
 */
export async function typeAwareRequests(
  directory: string,
  ruleSets: readonly NamedRules[],
  { environment, timeoutMs }: Lint,
): Promise<(string | undefined)[]> {
  await mkdir(directory);
  const files = ruleSets.map((_rules, index) => path.join(directory, sampleName(index)));
  await Promise.all(files.map((file) => writeFile(file, '')));
  const recorder = path.join(directory, 'recorder');
  const config = path.join(directory, 'oxlintrc.json');
  const overrides = ruleSets.map((rules, index) => ({ files: [sampleName(index)], rules }));
  await writeFile(recorder, RECORDER, { mode: OWNER_EXECUTABLE });
  await writeFile(
    config,
    JSON.stringify({ plugins: ['typescript'], categories: { correctness: 'off' }, overrides }),
  );
  const { command, prefix } = oxlintCommand(environment);
  await spawnJsonAsync(
    [
      ...prefix,
      '--config',
      config,
      '--format',
      'json',
      '--no-ignore',
      '--disable-nested-config',
      '--type-aware',
      ...files,
    ],
    {
      command,
      cwd: directory,
      env: { ...environment, OXLINT_TSGOLINT_PATH: recorder },
      context: 'oxlint',
      timeoutMs,
      acceptedStatuses: [0, 1],
    },
  );
  const [recorded] = await Promise.allSettled([readFile(path.join(directory, RECORDED), 'utf8')]);
  const requests = recordedRules(
    recorded.status === 'fulfilled' ? parseJson(recorded.value) : undefined,
  );
  return files.map((file) => requests.get(path.basename(file)));
}
