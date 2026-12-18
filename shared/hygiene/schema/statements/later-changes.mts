import type { ForeignKeyFact, MigrationSchema, SchemaChange } from '../schema-types.mts';

type Located = { readonly order: number; readonly set: string; readonly change: SchemaChange };
type Key = {
  readonly table: string | undefined;
  readonly columns: readonly (string | undefined)[];
  readonly name: string | undefined;
};

const NATURAL = new Intl.Collator('en', { numeric: true });
const FOLDER_PER_MIGRATION = /^(.*)\/[^/]+\/migration\.sql$/u;

function setOf(file: string): string {
  return FOLDER_PER_MIGRATION.exec(file)?.[1] ?? file.slice(0, Math.max(0, file.lastIndexOf('/')));
}

export function migrationOrder(schemas: readonly MigrationSchema[]): MigrationSchema[] {
  return [...schemas].sort((left, right) => NATURAL.compare(left.file, right.file));
}

export function laterChanges(
  ordered: readonly MigrationSchema[],
): (index: number, foreignKey: ForeignKeyFact) => Key[] | undefined {
  const changes: Located[] = ordered.flatMap(({ file, schema }, order) =>
    (schema.changes ?? []).map((change) => ({ order, set: setOf(file), change })),
  );
  return (index, foreignKey) => {
    const own = setOf(ordered[index]?.file ?? '');
    const { table, columns, name } = foreignKey;
    const names: Key[] = [{ table, columns, name }];
    for (const { order, set, change } of changes) {
      const key = names.at(-1);
      const later = order > index || (order === index && change.at > foreignKey.at);
      if (key === undefined || set !== own || !later) {
        continue;
      }
      const next = applied(key, change);
      if (next === undefined) {
        return undefined;
      }
      names.push(next);
    }
    return names;
  };
}

type KeyStep = (key: Key, change: SchemaChange) => Key | undefined;

const KEY_STEPS: Readonly<Record<SchemaChange['kind'], KeyStep>> = {
  'drop-table': () => undefined,
  'drop-column': (key, change) => (key.columns.includes(change.name) ? undefined : key),
  'drop-constraint': (key, change) =>
    key.name !== undefined && key.name === change.name ? undefined : key,
  'rename-table': (key, change) => ({ ...key, table: change.to }),
  'rename-column': (key, change) => ({
    ...key,
    columns: key.columns.map((column) => (column === change.name ? change.to : column)),
  }),
  'rename-constraint': (key, change) =>
    key.name === change.name ? { ...key, name: change.to } : key,
};

function applied(key: Key, change: SchemaChange): Key | undefined {
  if (change.table !== key.table) {
    return key;
  }
  return KEY_STEPS[change.kind](key, change);
}
