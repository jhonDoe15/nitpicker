import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFileTree } from '../../test-support/file-tree.mts';
import {
  createAnalyzerRunnerProject,
  removeAnalyzerRunnerProject,
} from './test-support/analyzer-runner-project.mts';
import { runCodingStandards, runStructure } from './repository.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';

const STANDARDS = 'languages/typescript/preset/coding-standards/check.mjs';
const STRUCTURE = 'languages/typescript/preset/structure/analyze.mjs';

async function inProject<T>(
  project: ReturnType<typeof createAnalyzerRunnerProject>,
  run: (options: QualityAreaOptions) => Promise<T>,
): Promise<T> {
  try {
    return await run(project.options);
  } finally {
    removeAnalyzerRunnerProject(project.directory);
  }
}

describe('the coding standard sites of a change', () => {
  it('compares them with the recorded inventory and words a site without a message', async () => {
    const signals =
      "[{ rule: 'r', file: 'a.ts', source: 's', count: 1 }, { rule: 'r', file: 'b.ts', source: 't', count: 1, message: null }, { rule: 'r', file: 'c.ts', source: 'u', count: 1, message: 'told' }]";
    const project = createAnalyzerRunnerProject({
      name: 'standards',
      analyzer: STANDARDS,
      analyzerFunction: 'collectSignals',
      body: 'return [];',
      extraFiles: {
        'project/inventory.json': '{"sites":[]}',
        [`policy/${STANDARDS}`]: [
          'export function collectSignals() { return []; }',
          'export function collectArchitectureSignals() { return []; }',
          `export function compareSignals() { return ${signals}; }`,
        ].join('\n'),
      },
    });

    const findings = await inProject(project, (options) =>
      runCodingStandards({
        ...options,
        projectPolicyRoot: options.projectRoot,
        legacyInventory: 'inventory.json',
        baselineRoot: options.policyRoot,
      }),
    );

    expect(findings.map(({ message }) => message)).toEqual([
      'New coding-standard site: s',
      'New coding-standard site: t',
      'told',
    ]);
  });
});

describe('the structure of several source roots', () => {
  it.each([
    [['src'], ['summary:files']],
    [
      ['src', 'lib'],
      ['src|summary:files', 'lib|summary:files'],
    ],
  ])('keys the totals of %j by root', async (sourceRoots, identities) => {
    const project = createAnalyzerRunnerProject({
      name: 'structure',
      analyzer: STRUCTURE,
      analyzerFunction: 'analyzeProductionFiles',
      extraFiles: { 'project/a.ts': '' },
      body: "return { summary: { files: 1 }, functions: [{ source: 'a.ts', function: 'f', start: 1, end: 1, lines: 1 }] };",
    });
    writeFileTree(project.directory, {
      'policy.json': JSON.stringify({ exclude: [], layout: { sourceRoots }, exceptions: [] }),
      [path.join('project', 'src', 'a.ts')]: '',
      [path.join('project', 'lib', 'b.ts')]: '',
    });

    const findings = await inProject(project, runStructure);

    expect(
      findings.filter(({ rule }) => rule === 'structure').map(({ identity }) => identity),
    ).toEqual(identities);
  });
});
