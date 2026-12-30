import { readFileSync, writeFileSync } from 'node:fs';
import { resolveHeadPolicy } from '../../../languages/typescript/preset/head-policy.mts';
import { typedFindings } from '../../../languages/typescript/preset/structure/test-support/typed-findings.mts';

const TEST_CODE = /(?:\.(?:test|spec)\.|(?:^|\/)(?:__tests__|__mocks__|tests?|e2e|app-tests)\/)/u;
const [projectRoot = '', list = '', out = '', rule = '', folders = ''] = process.argv.slice(2);
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((file) => file !== '');
const topFolders = [
  ...new Set(files.filter((file) => file.includes('/')).map((file) => file.split('/')[0] ?? '')),
]
  .filter((folder) => !folder.startsWith('.'))
  .toSorted();
const configured = folders === 'every-folder' ? { layout: { sourceRoots: topFolders } } : {};
const policy = { ...resolveHeadPolicy(configured, projectRoot) };
const found = typedFindings(projectRoot, [rule], policy);
const failed = found.find(({ classification }) => classification === 'tool-error');
if (failed !== undefined) {
  throw new Error(`an empty result would read as clean: ${failed.message}`);
}
const listed = new Set(files);
const findings = found
  .filter(({ path: file }) => listed.has(file) && !TEST_CODE.test(file))
  .map((finding) => ({ ...finding, file: finding.path, line: finding.location?.line, column: 0 }));
writeFileSync(out, JSON.stringify({ findings }));
