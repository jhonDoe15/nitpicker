import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../../core/tooling/tool-resolution.mts';
import { resolveHeadPolicy as untypedResolveHeadPolicy } from '../../../../preset/head-policy.mts';
import type { Finding } from '../../../static-checks/shared.mts';
import { runTypecheck } from '../../../static-checks/typescript.mts';

const resolveHeadPolicy: (
  config: Readonly<Record<string, unknown>>,
  projectRoot: string,
) => unknown = untypedResolveHeadPolicy;

const roots: string[] = [];
const ownModules = new Set<string>();

export function removeTypecheckProjects(): void {
  vi.unstubAllEnvs();
  ownModules.clear();
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
}

export function typecheckProject(
  files: Readonly<Record<string, string>>,
  { linkModules = true }: { readonly linkModules?: boolean } = {},
): string {
  const directory = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-typecheck-fp-')));
  roots.push(directory);
  const root = path.join(directory, 'head');
  for (const [name, text] of Object.entries(files)) {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  if (linkModules) {
    symlinkSync(path.join(PACKAGE_ROOT, 'node_modules'), path.join(root, 'node_modules'), 'dir');
  } else {
    ownModules.add(root);
  }
  return root;
}

export async function typecheckFindings(
  root: string,
  config: Readonly<Record<string, unknown>> = {},
): Promise<Finding[]> {
  const policy = path.join(path.dirname(root), 'policy.json');
  writeFileSync(policy, JSON.stringify(resolveHeadPolicy(config, root)));
  vi.stubEnv('NITPICKER_POLICY', policy);
  return runTypecheck({
    analyzerName: 'typescript-typecheck',
    kind: 'typecheck',
    projectRoot: root,
    policyRoot: PACKAGE_ROOT,
    toolRoot: PACKAGE_ROOT,
    liveProjectRoot: ownModules.has(root) ? root : PACKAGE_ROOT,
    configRelativePath: 'languages/typescript/preset/defaults/tsconfig.quality.json',
    ignoreRelativePath: undefined,
    includeOnly: undefined,
    exclude: undefined,
    patterns: [],
    environment: { NITPICKER_POLICY: policy },
  });
}

export function ruleLines(findings: readonly Finding[]): string[] {
  return findings
    .map(({ rule, path: file, location }) => `${file}:${String(location?.line ?? 0)} ${rule}`)
    .toSorted();
}
