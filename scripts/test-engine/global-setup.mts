import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { engineWarnings } from './engine-warnings.mts';

const ROOT = fileURLToPath(new URL('../../', import.meta.url));

export function setup(): () => void {
  const { platform, arch } = process;
  const host = { platform, arch, root: ROOT, exists: existsSync };
  const warnings = engineWarnings(process.env, host);
  function report(): void {
    for (const warning of warnings) {
      process.stderr.write(`\n${warning}\n`);
    }
  }
  report();
  return report;
}
