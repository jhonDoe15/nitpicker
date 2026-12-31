import { strictEqual } from 'node:assert';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { readConfigObject } from '../../../languages/typescript/preset/project-configs/config-module.mts';
import { whenInvoked } from '../../../shared/entry/when-invoked.mjs';

const CONFIG_FILE = 'probe.config.mjs';
const PROJECT_FILES = {
  'package.json': '{"type":"module"}',
  [CONFIG_FILE]: "import { loaded } from 'probe-package';\nexport default { loaded };\n",
  'node_modules/probe-package/package.json':
    '{"name":"probe-package","type":"module","exports":"./index.js","imports":{"#value":"./value.js"}}',
  'node_modules/probe-package/index.js': "export { loaded } from '#value';\n",
  'node_modules/probe-package/value.js': 'export const loaded = true;\n',
};

export function checkConfigLoad(): void {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-config-load-'));
  try {
    mkdirSync(path.join(folder, 'node_modules/probe-package'), { recursive: true });
    for (const [name, text] of Object.entries(PROJECT_FILES)) {
      writeFileSync(path.join(folder, name), text);
    }
    strictEqual(readConfigObject(folder, CONFIG_FILE)['loaded'], true);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

whenInvoked(import.meta.url, checkConfigLoad);
