import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { readRustSources } from '../../../languages/rust/adapters/structure/rust-sources.mts';
import { rustUnitFindings } from '../../../languages/rust/adapters/structure/engine/engine-findings.mts';

const [directory = '', out = ''] = process.argv.slice(2);
const root = path.resolve(directory);
const context = {
  projectRoot: root,
  liveRoot: root,
  environment: process.env,
  timeoutMs: 120_000,
  targetDirectory: path.join(root, 'target'),
  snapshot: 'head' as const,
};
const found = rustUnitFindings(context, readRustSources(root), { policy: {}, functions: [] });
const findings = found
  .filter((finding) => finding.rule === 'decided-condition')
  .map((finding) => ({
    file: finding.path,
    rule: finding.rule,
    line: finding.location?.line ?? 0,
    column: finding.location?.column ?? 0,
    message: finding.message,
  }));
writeFileSync(out, JSON.stringify({ findings }));
