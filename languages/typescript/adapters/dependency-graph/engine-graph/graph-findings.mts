import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { readReport, writeChecks } from './graph-checks.mts';
import { checkedCruise } from './engine-cruise.mts';

type ReadyGraph = {
  readonly modules: readonly {
    readonly source: string;
    readonly dependencies?: readonly object[];
  }[];
  readonly summary?: { readonly violations: readonly unknown[] };
};

type GraphProject = {
  readonly projectRoot: string;
  readonly policy?: object | undefined;
};

const NOT_FOLLOWED = { moduleSystem: 'es6', dynamic: false };

function cruised({ modules, summary = { violations: [] } }: ReadyGraph): string {
  const whole = modules.map(({ dependencies = [], ...module }) => ({
    ...module,
    dependencies: dependencies.map((dependency) => ({ ...NOT_FOLLOWED, ...dependency })),
  }));
  return JSON.stringify({ modules: whole, summary });
}

/** What the analyzer finds in a graph that is known already, such as the one a fix works on. */
export function graphFindings(
  graph: ReadyGraph,
  { projectRoot, policy = {} }: GraphProject,
  analyzer: string,
): unknown[] {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-graph-findings-'));
  try {
    const policyFile = path.join(folder, 'policy.json');
    writeFileSync(policyFile, JSON.stringify(policy));
    const project = { projectRoot, liveProjectRoot: projectRoot };
    const checks = writeChecks(folder, project, {
      ...engineEnvironment(),
      [HEAD_POLICY_ENV]: policyFile,
    });
    const told = parseJson(checkedCruise(cruised(graph), checks));
    return [...listOf(fieldOf(parseJson(readReport(folder, told, analyzer)), 'findings'))];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
