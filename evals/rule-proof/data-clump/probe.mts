import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { analyzeDesignSignals } from '../../../languages/typescript/preset/design/analyze.mts';
import {
  headPolicyEnvironment,
  withHeadPolicyFile,
} from '../../../languages/typescript/preset/head-policy.mts';
import { resolveLayoutFor } from '../../../languages/typescript/preset/layout.mts';
import { layoutTransformFor } from '../../../languages/typescript/preset/tool-configs.mts';

const TEMPLATE = 'languages/typescript/preset/defaults/tsconfig.quality.json';
const [directory = '', rule = '', out = ''] = process.argv.slice(2);
const root = path.resolve(directory);
const own = path.join(root, 'nitpicker.config.json');
const configured: object = existsSync(own) ? JSON.parse(readFileSync(own, 'utf8')) : {};
const policy = { exclude: [], layout: {}, thresholds: {}, ...configured, exceptions: [] };
const manifest = path.join(root, 'package.json');
const added = !existsSync(manifest);
const configPath = path.join(root, '.nitpicker-proof-tsconfig.json');
const template = readFileSync(path.resolve(import.meta.dirname, '../../..', TEMPLATE), 'utf8');

if (added) {
  writeFileSync(manifest, JSON.stringify({ name: 'proof-case', private: true }));
}
try {
  const transform = layoutTransformFor(TEMPLATE, resolveLayoutFor(policy));
  writeFileSync(configPath, transform?.(template, configPath) ?? template);
  const found = withHeadPolicyFile(policy, (policyFile: string) =>
    analyzeDesignSignals({
      projectRoot: root,
      configPath,
      environment: { ...process.env, ...headPolicyEnvironment(policyFile) },
      analyzerName: 'structure',
    }),
  );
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
} finally {
  rmSync(configPath, { force: true });
  if (added) {
    rmSync(manifest, { force: true });
  }
}
