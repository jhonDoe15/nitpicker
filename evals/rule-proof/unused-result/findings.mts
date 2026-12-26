import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import {
  resolveHeadPolicy,
  readHeadPolicy,
  readLayout,
} from '../../../languages/typescript/preset/head-policy.mts';
import { HEAD_POLICY_ENV } from '../../../shared/head-policy.mts';
import { withCallFacts } from '../../../languages/typescript/preset/design/model/call-facts.mts';
import type { DesignFacts } from '../../../languages/typescript/preset/design/design-types.mts';
import { loadPackages } from '../../../languages/typescript/preset/unused-api/workspace/packages.mts';
import { repeatedCallerStepFindings } from '../../../shared/rules/design/results/callers/repeated-caller-step.mts';
import { unreadResultFieldFindings } from '../../../shared/rules/design/results/callers/unread-result-field.mts';
import { needlessParameterFindings } from '../../../shared/rules/design/results/needless-parameter.mts';
import { unusedResultFindings } from '../../../shared/rules/design/results/unused-result.mts';
import type { DesignFinding } from '../../../shared/rules/design/typed/design-types.mts';

const TEST_CODE = /(?:\.(?:test|spec)\.|(?:^|\/)(?:__tests__|__mocks__|tests?|e2e|app-tests)\/)/u;
const [projectRoot = '', list = '', out = '', rule = '', folders = ''] = process.argv.slice(2);
const policy = path.join(mkdtempSync(path.join(tmpdir(), 'rule-proof-policy-')), 'policy.json');
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((file) => file !== '');
const topFolders = [
  ...new Set(files.filter((file) => file.includes('/')).map((file) => file.split('/')[0] ?? '')),
]
  .filter((folder) => !folder.startsWith('.'))
  .toSorted();
const configured = folders === 'every-folder' ? { layout: { sourceRoots: topFolders } } : {};
writeFileSync(policy, JSON.stringify(resolveHeadPolicy(configured, projectRoot)));
const environment = { ...process.env, [HEAD_POLICY_ENV]: policy };
const layout = readLayout(environment);
const facts = withCallFacts(
  {
    modules: files
      .filter(
        (file) =>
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
    importers: [],
  },
);
const finding: DesignFinding = (found) => [found as unknown as ReturnType<DesignFinding>[number]];
const evaluators = new Map([
  ['unused-result', unusedResultFindings],
  ['needless-parameter', needlessParameterFindings],
  ['repeated-caller-step', repeatedCallerStepFindings],
  ['unread-result-field', unreadResultFieldFindings],
]);
const evaluate = evaluators.get(rule);
if (evaluate === undefined) {
  throw new Error(`no call fact rule is named ${rule}`);
}
const findings = evaluate(
  facts as unknown as Parameters<typeof unusedResultFindings>[0],
  finding,
).map((found) => ({
  ...found,
  file: (found as unknown as { readonly path: string }).path,
  column: 0,
}));
writeFileSync(out, JSON.stringify({ findings }));
