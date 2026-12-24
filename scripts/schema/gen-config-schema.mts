import { writeFileSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import { format, resolveConfig } from 'prettier';
import { buildConfigSchema } from '../../core/configuration/schema/config-schema.mts';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';

const repositoryRoot = path.resolve(import.meta.dirname, '../..');
const SCHEMA_FILE = path.join(repositoryRoot, 'spec/config.schema.json');

export async function renderConfigSchema(): Promise<string> {
  const options = (await resolveConfig(SCHEMA_FILE)) ?? {};
  return format(JSON.stringify(buildConfigSchema()), { ...options, parser: 'json' });
}

export async function isStale(): Promise<boolean> {
  return (await renderConfigSchema()) !== (await readFile(SCHEMA_FILE, 'utf8'));
}

await whenInvoked(import.meta.url, async () => {
  writeFileSync(SCHEMA_FILE, await renderConfigSchema());
});
