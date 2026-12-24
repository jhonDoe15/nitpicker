import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { resolveHeadPolicy as untypedResolveHeadPolicy } from '../../../../preset/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import type { Finding } from '../../../static-checks/shared.mts';
import { runTypecheck } from '../../../static-checks/typescript.mts';

const resolveHeadPolicy: (
  config: Readonly<Record<string, unknown>>,
  projectRoot: string,
) => unknown = untypedResolveHeadPolicy;

const PROJECTS_FOLDER = path.join(tmpdir(), `nitpicker-typecheck-fp-${String(process.pid)}`);

export function removeTypecheckProjects(): void {
  vi.unstubAllEnvs();
  rmSync(PROJECTS_FOLDER, { recursive: true, force: true });
}

export function typecheckProject(
  files: Readonly<Record<string, string>>,
  { linkModules }: { readonly linkModules: boolean } = { linkModules: true },
): string {
  mkdirSync(PROJECTS_FOLDER, { recursive: true });
  const directory = realpathSync(mkdtempSync(path.join(PROJECTS_FOLDER, 'project-')));
  const root = path.join(directory, 'head');
  for (const [name, text] of Object.entries(files)) {
    const file = path.resolve(root, name);
    if (!file.startsWith(`${root}${path.sep}`)) {
      throw new Error(`${name} is outside the project`);
    }
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  if (linkModules) {
    symlinkSync(path.join(PACKAGE_ROOT, 'node_modules'), path.join(root, 'node_modules'), 'dir');
  }
  return root;
}

export async function typecheckFindings(
  root: string,
  config: Readonly<Record<string, unknown>> = {},
  environment: Environment = {},
): Promise<Finding[]> {
  const policy = `${root}.policy.json`;
  await writeFile(policy, JSON.stringify(resolveHeadPolicy(config, root)));
  vi.stubEnv('NITPICKER_POLICY', policy);
  return runTypecheck({
    analyzerName: 'typescript-typecheck',
    kind: 'typecheck',
    projectRoot: root,
    policyRoot: PACKAGE_ROOT,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot: root,
    configRelativePath: 'languages/typescript/preset/defaults/tsconfig.quality.json',
    ignoreRelativePath: undefined,
    includeOnly: undefined,
    exclude: undefined,
    patterns: [],
    environment: { ...environment, NITPICKER_POLICY: policy },
  });
}

export function ruleLines(findings: readonly Finding[]): string[] {
  return findings
    .map(({ rule, path: file, location }) => `${file}:${String(location?.line ?? 0)} ${rule}`)
    .toSorted();
}
