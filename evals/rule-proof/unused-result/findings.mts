import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { resolveHeadPolicy } from '../../../languages/typescript/preset/head-policy.mts';
import { HEAD_POLICY_ENV } from '../../../shared/head-policy.mts';
import { withCallFacts } from '../../../languages/typescript/preset/design/model/call-facts.mts';
import type { DesignFacts } from '../../../languages/typescript/preset/design/design-types.mts';
import {
  loadPackages,
  readHeadPolicy,
  readLayout,
} from '../../../languages/typescript/preset/design/typed/views.mts';
import { needlessParameterFindings } from '../../../shared/rules/design/results/needless-parameter.mts';
import { unusedResultFindings } from '../../../shared/rules/design/results/unused-result.mts';
import type { DesignFinding } from '../../../shared/rules/design/typed/design-types.mts';

const TEST_CODE = /(?:\.(?:test|spec)\.|(?:^|\/)(?:__tests__|__mocks__|tests?|e2e|app-tests)\/)/u;
const [projectRoot = '', list = '', out = '', rule = ''] = process.argv.slice(2);
const policy = path.join(mkdtempSync(path.join(tmpdir(), 'rule-proof-policy-')), 'policy.json');
writeFileSync(policy, JSON.stringify(resolveHeadPolicy({}, projectRoot)));
const environment = { ...process.env, [HEAD_POLICY_ENV]: policy };
const layout = readLayout(environment);
const facts = withCallFacts(
  {
    modules: readFileSync(list, 'utf8')
      .split('\n')
      .filter(
        (file) =>
          file !== '' &&
          !layout.isGeneratedPath(file) &&
          !layout.isTestPath(file) &&
          !layout.isTestFile(file) &&
          !TEST_CODE.test(file),
      )
      .map((file) => ({ file })),
  } as unknown as DesignFacts,
  {
    projectRoot,
    layout,
    packagesInfo: loadPackages(projectRoot, layout),
    frameworks: readHeadPolicy(environment).frameworks,
    environment,
  },
);
const finding: DesignFinding = (found) => [found as unknown as ReturnType<DesignFinding>[number]];
const evaluate = rule === 'unused-result' ? unusedResultFindings : needlessParameterFindings;
const findings = evaluate(facts as unknown as Parameters<typeof evaluate>[0], finding).map(
  (found) => ({ ...found, file: (found as unknown as { readonly path: string }).path, column: 0 }),
);
writeFileSync(out, JSON.stringify({ findings }));
