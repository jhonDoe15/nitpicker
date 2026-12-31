import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { fieldOf, fieldsOf, messageOf } from '../../../../../../shared/values/readers.mts';
import { isInvokedModule } from '../../../typed/output/invoked-module.mts';

const READ_KEYS = ['build', 'optimizeDeps', 'resolve', 'root', 'ssr', 'test'];

const COMMANDS = ['serve', 'build'];
const MODES = ['development', 'production'];

type Callable = (...values: readonly unknown[]) => unknown;

function isCallable(value: unknown): value is Callable {
  return typeof value === 'function';
}

type Slot = {
  readonly value: unknown;
  readonly above: readonly unknown[];
  readonly holder: object;
  readonly key: string;
};

function emptyCopy(value: object): object {
  return Array.isArray(value) ? [] : {};
}

function filledSlot({ value, above, holder, key }: Slot): readonly Slot[] {
  if (typeof value !== 'object' || value === null) {
    const isDropped = isCallable(value) || typeof value === 'symbol';
    Reflect.set(holder, key, isDropped ? undefined : value);
    return [];
  }
  const copy = emptyCopy(value);
  const entries: ReadonlyArray<readonly [string, unknown]> = Object.entries(value);
  Reflect.set(holder, key, copy);
  return above.includes(value)
    ? []
    : entries.map(([name, item]) => ({
        value: item,
        above: [...above, value],
        holder: copy,
        key: name,
      }));
}

function jsonCopy(config: unknown): unknown {
  const root = {};
  const slots: Slot[] = [{ value: config, above: [], holder: root, key: 'copy' }];
  for (const slot of slots) {
    for (const inside of filledSlot(slot)) {
      slots.push(inside);
    }
  }
  return fieldOf(root, 'copy');
}

function readPart(config: unknown): unknown {
  if (typeof config !== 'object' || config === null) {
    return jsonCopy(config);
  }
  return jsonCopy(
    Object.fromEntries(Object.entries(config).filter(([key]) => READ_KEYS.includes(key))),
  );
}

async function answersOf(config: unknown): Promise<unknown> {
  if (!isCallable(config)) {
    return readPart(config);
  }
  const answers: unknown[] = [];
  for (const command of COMMANDS) {
    for (const mode of MODES) {
      answers.push(readPart(await config({ command, mode, ssrBuild: undefined })));
    }
  }
  return answers;
}

/** The parts of a config that the engine reads; a function config becomes the list of its answers. */
export async function configValue(config: unknown): Promise<unknown> {
  if (!Array.isArray(config)) {
    return await answersOf(config);
  }
  const items: readonly unknown[] = config;
  const values: unknown[] = [];
  for (const item of items) {
    values.push(await answersOf(item));
  }
  return values.flat();
}

async function loaderOf(dist: string): Promise<Callable> {
  const file = path.join(dist, 'util', 'loader.js');
  const load = fieldOf(fieldsOf(await import(pathToFileURL(file).href)), '_load');
  if (!isCallable(load)) {
    throw new TypeError(`knip has no config loader in ${file}`);
  }
  return load;
}

async function writeValues([dist = '', out = '', ...files]: readonly string[]): Promise<void> {
  const load = await loaderOf(dist);
  const values: Record<string, unknown> = {};
  for (const file of files) {
    values[file] = await configValue(await load(path.join(process.cwd(), file)));
  }
  writeFileSync(out, JSON.stringify(values));
}

if (isInvokedModule(import.meta.url)) {
  try {
    await writeValues(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`${messageOf(error)}\n`);
    process.exitCode = 1;
  }
  process.exit();
}
