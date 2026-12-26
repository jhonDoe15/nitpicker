import { mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { onTestFinished, vi } from 'vitest';
import { engineEnvironment } from '../../../../../../../shared/engine/engine-environment.config.mts';
import { compareText } from '../../../../../../../shared/paths/path-order.mts';
import { writeFileTree } from '../../../../test-support/file-tree.mts';
import { runDeadCode } from '../../../runners/repository.mts';

const packageRoot = path.resolve(import.meta.dirname, '../../../../../../..');

function projectWith(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-dead-code-'));
  onTestFinished(() => {
    rmSync(root, { recursive: true, force: true });
    vi.unstubAllEnvs();
  });
  symlinkSync(path.join(packageRoot, 'node_modules'), path.join(root, 'node_modules'));
  writeFileTree(root, files);
  return root;
}

export async function deadCodeIn(
  files: Readonly<Record<string, string>>,
  folder = '.',
  rules: readonly string[] = ['files', 'exports', 'types', 'test-only-export'],
): Promise<string[]> {
  const root = projectWith(files);
  const policyFile = path.join(root, '.nitpicker-test-policy.json');
  const layout = { sourceRoots: ['src'] };
  await writeFile(
    policyFile,
    JSON.stringify({ exclude: [], layout, exceptions: [], thresholds: {} }),
  );
  vi.stubEnv('NITPICKER_POLICY', policyFile);
  const findings = await runDeadCode({
    projectRoot: path.join(root, folder),
    projectPolicyRoot: packageRoot,
    policyRoot: packageRoot,
    toolRoot: packageRoot,
    liveProjectRoot: packageRoot,
    analyzerName: 'dead-code',
    kind: 'dead-code',
    snapshot: 'head',
    legacyInventory: '',
    crapScoreLimit: 0,
    baselineRoot: undefined,
    baselineMovesFile: undefined,
    mutationScope: undefined,
    environment: engineEnvironment(),
  });
  return findings
    .filter(({ rule }) => rules.includes(rule))
    .map(({ rule, path: file, symbol }) =>
      rule === 'files' ? `${rule} ${file}` : `${rule} ${file} ${String(symbol)}`,
    )
    .toSorted(compareText);
}
