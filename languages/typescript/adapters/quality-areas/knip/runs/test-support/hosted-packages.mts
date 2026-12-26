import path from 'node:path';
import { vi } from 'vitest';
import { startRunHosts } from '../../../../../../../core/projects/run/execution/run-hosts/run-hosts.mts';
import {
  RUN_HOSTS_VARIABLE,
  runOnRunHost,
} from '../../../../../../../shared/processes/run-hosts/run-host-client.mts';
import { testOptions } from '../../../../test-runners/test-support/test-options.mts';
import { runNodeTool } from '../../../typed/tooling.mts';
import { type KnipOutcome, knipReports } from '../../knip-run.mts';

export const WITH_KNIP = { NITPICKER_DEAD_CODE_ENGINE: 'off' };

const CONFIG = { entry: ['src/index.ts'], project: ['src/**/*.ts'] };

type Outcomes = {
  readonly alone: string[];
  readonly outcomes: unknown[];
  readonly statuses: (number | undefined)[];
};

function comparable(outcome: KnipOutcome): unknown {
  if (outcome instanceof Error) {
    return outcome.message.split('\n', 1).join('');
  }
  return JSON.stringify(outcome, (_, value: unknown) =>
    Array.isArray(value)
      ? value.toSorted((left, right) => JSON.stringify(left).localeCompare(JSON.stringify(right)))
      : value,
  );
}

async function reportsOf(folders: readonly string[], address: string): Promise<Outcomes> {
  vi.stubEnv(RUN_HOSTS_VARIABLE, address);
  const alone: string[] = [];
  const outcomes: unknown[] = [];
  const statuses: (number | undefined)[] = [];
  for (const folder of folders) {
    const options = testOptions({
      projectRoot: folder,
      liveProjectRoot: folder,
      environment: WITH_KNIP,
    });
    const reports = await knipReports(options, [CONFIG, { ...CONFIG, includeEntryExports: true }], {
      run: (request) => {
        alone.push(path.basename(folder));
        return runNodeTool(request);
      },
      host: async (request) => {
        const answer = await runOnRunHost(request);
        statuses.push(answer?.status);
        return answer;
      },
    });
    for (const report of reports) {
      outcomes.push(comparable(report));
    }
  }
  return { alone, outcomes, statuses };
}

type Comparison = {
  readonly sentBack: readonly string[];
  readonly statuses: readonly (number | undefined)[];
  readonly hosted: readonly unknown[];
  readonly apart: readonly unknown[];
};

export async function hostedAndAlone(root: string, names: readonly string[]): Promise<Comparison> {
  const folders = names.map((name) => path.join(root, name));
  const hosts = await startRunHosts({});
  try {
    const hosted = await reportsOf(folders, hosts.environment[RUN_HOSTS_VARIABLE] ?? '');
    const apart = await reportsOf(folders, '');
    return {
      sentBack: hosted.alone,
      statuses: hosted.statuses,
      hosted: hosted.outcomes,
      apart: apart.outcomes,
    };
  } finally {
    await hosts.close();
  }
}

export function packageFiles(
  name: string,
  files: Readonly<Record<string, string>> = {},
  manifest: object = {},
): Record<string, string> {
  const all = {
    'package.json': JSON.stringify({ name, private: true, ...manifest }),
    'src/index.ts': `export { ${name} } from './lib';\n`,
    'src/lib.ts': `export const ${name} = 1;\nexport const unused_${name} = 2;\n`,
    ...files,
  };
  return inFolder(name, all);
}

export function inFolder(
  folder: string,
  files: Readonly<Record<string, string>>,
): Record<string, string> {
  return Object.fromEntries(
    Object.entries(files).map(([file, text]) => [path.posix.join(folder, file), text]),
  );
}

export const LINTED = { devDependencies: { eslint: '9.0.0' } };

export function mentioned(outcome: unknown, pattern: RegExp): string[] {
  return [...new Set(String(outcome).match(pattern))].toSorted();
}

export function configNoting(owner: string): string {
  return [
    `const owner = ${owner};`,
    "const seen = owner.seenBefore ?? 'nothing';",
    "Object.defineProperty(owner, 'seenBefore', { value: 'something', configurable: true });",
    'module.exports = { plugins: [seen] };',
    '',
  ].join('\n');
}
