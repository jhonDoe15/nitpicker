import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { prepareEngine } from '../build-engine/build-engine.mts';
import { attempt } from '../../shared/values/attempt/attempt.mts';
import { messageOf } from '../../shared/values/readers.mts';
import { findEngine } from '../../shared/engine/engine-binary.mts';
import { engineWarnings } from './engine-warnings.mts';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));

export function setup(
  project: { readonly config: { readonly root: string } } = { config: { root: ROOT } },
): () => void {
  const root = project.config.root;
  const { platform, arch } = process;
  const host = { platform, arch, root, exists: existsSync };
  if (!process.env['NITPICKER_ENGINE'] && findEngine({}, host) === undefined) {
    const restored = attempt(() =>
      prepareEngine(root, { mode: 'restore', environment: process.env }),
    );
    if (!restored.ok) {
      process.stderr.write(`Shared engine cache unavailable: ${messageOf(restored.error)}\n`);
    }
  }
  const warnings = engineWarnings(process.env, host);
  function report(): void {
    for (const warning of warnings) {
      process.stderr.write(`\n${warning}\n`);
    }
  }
  report();
  return report;
}
