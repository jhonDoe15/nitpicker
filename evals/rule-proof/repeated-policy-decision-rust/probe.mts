import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { rustDepthFindings } from '../../../languages/rust/adapters/rules/depth-rules.mts';
import { DESIGN_RULE_IDS } from '../../../shared/project-rules/design/design-rules.mts';

const [list = '', directory = '', out = '', rule = DESIGN_RULE_IDS.repeatedPolicyDecision] =
  process.argv.slice(2);
const root = path.resolve(directory);
const built = path.resolve(import.meta.dirname, '../../../engine/target/release/nitpicker-engine');
const engine = process.env['NITPICKER_ENGINE'] ?? built;
const files = readFileSync(list, 'utf8')
  .split('\n')
  .filter((file) => file.endsWith('.rs'))
  .map((file) => path.resolve(file))
  .map((file) => ({ file, shown: path.relative(root, file).replaceAll('\\', '/') }))
  .filter(({ shown }) => !/(?:^|\/)(?:tests|benches)\//u.test(shown));
const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-rust-design-'));

try {
  const listed = path.join(work, 'files.txt');
  const report = path.join(work, 'report.json');
  writeFileSync(listed, files.map(({ file, shown }) => `${file}\t${shown}`).join('\n'));
  const options = ['rust', '--files', listed, '--rules', '', '--depth'];
  execFileSync(engine, [...options, '--out', report], { stdio: ['ignore', 'ignore', 'inherit'] });
  const sources = files.map(({ shown }) => ({ path: shown, text: '', test: false, testLines: [] }));
  const found = rustDepthFindings(JSON.parse(readFileSync(report, 'utf8')), sources, {});
  const findings = found
    .filter((finding) => finding.rule === rule)
    .map((finding) => ({
      file: finding.path,
      rule: finding.rule,
      line: finding.location?.line ?? 0,
      column: 1,
      message: finding.message,
    }));
  writeFileSync(out, JSON.stringify({ findings }));
} finally {
  rmSync(work, { recursive: true, force: true });
}
