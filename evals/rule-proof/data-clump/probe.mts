import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTypedCheckParts } from '../../../languages/typescript/adapters/typed-engine/typed-checks.mts';
import { designPlan } from '../../../languages/typescript/preset/design/analyze.mts';
import {
  headPolicyEnvironment,
  withHeadPolicyFile,
} from '../../../languages/typescript/preset/head-policy.mts';
import { resolveLayoutFor } from '../../../languages/typescript/preset/layout.mts';
import { layoutTransformFor } from '../../../languages/typescript/preset/tool-configs.mts';
import { isUnanswered } from '../../../shared/engine/notices/notice-scope.mts';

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
  const found = withHeadPolicyFile(policy, (policyFile: string) => {
    const environment = { ...process.env, ...headPolicyEnvironment(policyFile) };
    const request = { projectRoot: root, configPath, environment, analyzerName: 'structure' };
    const plan = designPlan(request);
    const [result] = plan.part === undefined ? [] : runTypedCheckParts([plan.part], environment);
    if (isUnanswered(result)) {
      throw new Error('the engine did not answer, so an empty result would read as clean');
    }
    return plan.finish(result);
  });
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
