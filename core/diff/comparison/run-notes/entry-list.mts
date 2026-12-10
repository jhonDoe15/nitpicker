import { isRecord } from '../schema/values.mts';

type Fields = Readonly<Record<string, unknown>>;

/**
 * Reads an optional list of objects of an analyzer report: undefined stays undefined, anything but an array of
 * objects with only `fields` is an error naming `context`, and `read` turns each entry into its value.
 */
export function parseEntryList<Entry>(
  value: unknown,
  context: string,
  { fields, read }: { fields: ReadonlySet<string>; read: (entry: Fields, where: string) => Entry },
): Entry[] | undefined {
  if (value === undefined) {
    return undefined;
  }
  if (!Array.isArray(value)) {
    throw new TypeError(`${context} must be an array`);
  }
  return value.map((entry: unknown, index: number) => {
    const where = `${context}[${String(index)}]`;
    if (!isRecord(entry)) {
      throw new TypeError(`${where} must be an object`);
    }
    const extra = Object.keys(entry).find((key) => !fields.has(key));
    if (extra !== undefined) {
      throw new TypeError(`${where}.${extra} is not a supported field`);
    }
    return read(entry, where);
  });
}
