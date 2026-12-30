import { describe, expect, it } from 'vitest';
import { createAnalyzerRunnerProject, inProject } from './test-support/analyzer-runner-project.mts';
import { runCodingStandards } from './repository.mts';

const STANDARDS = 'languages/typescript/preset/coding-standards/check.mjs';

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
