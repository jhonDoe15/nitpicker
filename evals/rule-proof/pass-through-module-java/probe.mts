import { readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import {
  DESIGN_FACTS_FAILURE_RULE,
  designFindings,
} from '../../../languages/java/adapters/design/design-findings.mts';

const [directory = '', rule = '', out = ''] = process.argv.slice(2);
const SOURCES = 'src/main/java';
const modules = readdirSync(directory, { recursive: true, encoding: 'utf8' })
  .map((entry) => entry.replaceAll('\\', '/'))
  .filter((entry) => entry === SOURCES || entry.endsWith(`/${SOURCES}`))
  .toSorted();
const found = designFindings({
  projectRoot: path.resolve(directory),
  listModules: () =>
    modules.map((root) => ({
      dir: path.posix.normalize(path.posix.join(root, '../../..')),
      sourceRoots: [root],
      published: false,
    })),
  policy: undefined,
});
const failed = found.find((finding) => finding.rule === DESIGN_FACTS_FAILURE_RULE);
if (failed !== undefined) {
  throw new Error(failed.message);
}
const findings = found
  .filter((finding) => finding.rule === rule)
  .map((finding) => ({
    file: finding.path,
    rule,
    line: finding.location?.line ?? 0,
    column: finding.location?.column ?? 0,
    message: finding.message,
  }));
writeFileSync(out, JSON.stringify({ findings }));
