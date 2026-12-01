import { rmSync, writeFileSync } from 'node:fs';
import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import {
  optionOverrides,
  type Typescript7Overrides,
} from '../../../typescript-api/typescript7-options.mts';
import { fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';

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
  const { options, errors } = ts.parseJsonConfigFileContent(
    { ...fieldsOf(config.config), include: [], files: [] },
    ts.sys,
    path.dirname(configPath),
    undefined,
    configPath,
  );
  return errors.every(({ code }) => NO_INPUT_CODES.has(code)) ? options : undefined;
}

export function typescript7Overrides(
  configPath: string,
  ts: typeof TypeScript = typescriptApi(),
): Typescript7Overrides | undefined {
  const options = parsedOptions(configPath, ts);
  return options === undefined ? undefined : optionOverrides(options);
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
      compilerOptions: {
        ...fieldsOf(config['compilerOptions']),
        ...overrides.set,
        ...Object.fromEntries(overrides.unset.map((option) => [option, null])),
      },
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

// Why: the engine's TypeScript 7 compiler rejects removed options, so it gets a sibling config that extends the project's and overrides them.
export function withTypescript7Config<T>(configPath: string, run: (project: string) => T): T {
  const overrides = typescript7Overrides(configPath);
  if (overrides === undefined) {
    return run(configPath);
  }
  const translated = path.join(
    path.dirname(configPath),
    `.nitpicker-typescript7-${String(process.pid)}.tsconfig.json`,
  );
  const written = writeTranslated(
    translated,
    JSON.stringify({
      extends: `./${path.basename(configPath)}`,
      compilerOptions: {
        ...overrides.set,
        ...Object.fromEntries(overrides.unset.map((option) => [option, null])),
      },
    }),
  );
  if (written.kind === 'unwritable') {
    return run(configPath);
  }
  try {
    return run(translated);
  } finally {
    rmSync(translated, { force: true });
  }
}
