import { randomUUID } from 'node:crypto';
import { rmSync, writeFileSync } from 'node:fs';
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import {
  baseUrlOf,
  optionOverrides,
  refusedByTypescript7,
  removedOptions,
  type Typescript7Overrides,
} from '../../../typescript-api/typescript7-options.mts';
import { parsedByOlderApi } from '../../../typescript-api/older-config/older-config.mts';
import { importsWithoutInterop, olderDefaults } from '../project-defaults/older-defaults.mts';
import { fieldOf, fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { RUN_FILE_PREFIX } from '../../../../../shared/project-files/folders/entry-digests.mts';

const NO_INPUT_CODES = new Set([18002, 18003]);
export type { Typescript7Overrides };

function parsedOptions(
  configPath: string,
  ts: typeof TypeScript,
): TypeScript.CompilerOptions | undefined {
  const config = ts.readConfigFile(configPath, (file) => ts.sys.readFile(file));
  if (config.error !== undefined) {
    return undefined;
  }
  const { options, errors } = parsedByOlderApi(
    ts,
    { ...fieldsOf(config.config), include: [], files: [] },
    { directory: path.dirname(configPath), configPath },
  );
  return errors.every(({ code }) => NO_INPUT_CODES.has(code)) ? options : undefined;
}

export function typescript7Overrides(
  configPath: string,
  ts: typeof TypeScript = typescriptApi(),
): Typescript7Overrides | undefined {
  const options = parsedOptions(configPath, ts);
  if (options === undefined) {
    return undefined;
  }
  const overrides = optionOverrides(options);
  const defaults = olderDefaults(configPath, options);
  return Object.keys(defaults).length === 0
    ? overrides
    : { set: { ...defaults, ...overrides?.set }, unset: overrides?.unset ?? [] };
}

export function changedByTypescript7(
  configPath: string,
  ts: typeof TypeScript = typescriptApi(),
): boolean {
  const options = parsedOptions(configPath, ts);
  return (
    options !== undefined &&
    (removedOptions(options).length > 0 || baseUrlOf(options) !== undefined)
  );
}

export function hasNoInterop(configPath: string, ts: typeof TypeScript = typescriptApi()): boolean {
  const options = parsedOptions(configPath, ts);
  return options !== undefined && importsWithoutInterop(configPath, options);
}

export function needsOlderCompiler(
  configPath: string,
  ts: typeof TypeScript = typescriptApi(),
): boolean {
  const options = parsedOptions(configPath, ts);
  return options !== undefined && refusedByTypescript7(options);
}

export function withTypescript7CompilerOptions(
  compilerOptions: Readonly<Record<string, unknown>>,
  overrides: Typescript7Overrides,
): Record<string, unknown> {
  return {
    ...compilerOptions,
    ...overrides.set,
    ...Object.fromEntries(overrides.unset.map((option) => [option, null])),
  };
}

export async function withTypescript7Options<T>(
  configPath: string,
  run: () => Promise<T>,
): Promise<T> {
  const overrides = typescript7Overrides(configPath);
  if (overrides === undefined) {
    return run();
  }
  const original = await readFile(configPath, 'utf8');
  const config = valueOr(() => fieldsOf(parseJson(original)), undefined);
  if (config === undefined) {
    return run();
  }
  await writeFile(
    configPath,
    JSON.stringify({
      ...config,
      compilerOptions: withTypescript7CompilerOptions(
        fieldsOf(config['compilerOptions']),
        overrides,
      ),
    }),
  );
  try {
    return await run();
  } finally {
    await writeFile(configPath, original);
  }
}

type WriteOutcome = { readonly kind: 'written' } | { readonly kind: 'unwritable' };

function writeTranslated(file: string, text: string): WriteOutcome {
  try {
    writeFileSync(file, text);
    return { kind: 'written' };
  } catch {
    return { kind: 'unwritable' };
  }
}

function translatedPath(configPath: string): string {
  const name = `${RUN_FILE_PREFIX}typescript7-${String(process.pid)}-${randomUUID()}.tsconfig.json`;
  return path.join(path.dirname(configPath), name);
}

type TranslatedConfig = { readonly project: string; readonly remove: () => void };

function translatedConfig(configPath: string, translated: string): TranslatedConfig {
  const untouched = { project: configPath, remove: () => undefined };
  const ts = typescriptApi();
  const overrides = typescript7Overrides(configPath);
  if (overrides === undefined) {
    return untouched;
  }
  const read = ts.readConfigFile(configPath, (file) => ts.sys.readFile(file));
  const written = writeTranslated(
    translated,
    JSON.stringify({
      references: fieldOf(fieldOf(read, 'config'), 'references'),
      extends: `./${path.basename(configPath)}`,
      compilerOptions: {
        ...overrides.set,
        ...Object.fromEntries(overrides.unset.map((option) => [option, null])),
      },
    }),
  );
  if (written.kind === 'unwritable') {
    return untouched;
  }
  return {
    project: translated,
    remove: () => {
      rmSync(translated, { force: true });
    },
  };
}

export function withTypescript7Config<T>(
  configPath: string,
  run: (project: string) => T,
  translated = translatedPath(configPath),
): T {
  const { project, remove } = translatedConfig(configPath, translated);
  try {
    return run(project);
  } finally {
    remove();
  }
}

/** `withTypescript7Config` for a run that is still reading the config when it returns. */
export async function withTypescript7Project<T>(
  configPath: string,
  run: (project: string) => Promise<T>,
): Promise<T> {
  const { project, remove } = translatedConfig(configPath, translatedPath(configPath));
  try {
    return await run(project);
  } finally {
    remove();
  }
}
