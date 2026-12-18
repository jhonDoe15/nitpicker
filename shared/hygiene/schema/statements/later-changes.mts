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

function drops(key: Key, change: SchemaChange): boolean {
  switch (change.kind) {
    case 'drop-table':
      return true;
    case 'drop-column':
      return key.columns.includes(change.name);
    case 'drop-constraint':
      return key.name !== undefined && key.name === change.name;
    default:
      return false;
  }
}

function renamed(key: Key, change: SchemaChange): Key {
  switch (change.kind) {
    case 'rename-table':
      return { ...key, table: change.to };
    case 'rename-column':
      return {
        ...key,
        columns: key.columns.map((column) => (column === change.name ? change.to : column)),
      };
    case 'rename-constraint':
      return key.name === change.name ? { ...key, name: change.to } : key;
    default:
      return key;
  }
}

function applied(key: Key, change: SchemaChange): Key | undefined {
  if (change.table !== key.table) {
    return key;
  }
  return drops(key, change) ? undefined : renamed(key, change);
}
