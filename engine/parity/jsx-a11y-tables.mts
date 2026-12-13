// Writes the ARIA tables the engine's jsx-a11y rules read, from the aria-query and axobject-query packages the
// plugin reads them from (both Apache-2.0), one JSON array per line, in each package's own order.
// Usage: node engine/parity/jsx-a11y-tables.mts > engine/src/typescript/rules/jsx_a11y/data/tables.jsonl
import { createRequire } from 'node:module';
import { aria, dom, elementRoles, roleElements, roles } from 'aria-query';

type Attribute = { readonly name: string; readonly value?: unknown };
type Schema = { readonly name: string; readonly attributes?: readonly Attribute[] | undefined };
type ObjectTables = {
  readonly AXObjectRoles: Map<string, Set<{ readonly name: string }>>;
  readonly AXObjects: Map<string, { readonly type: string }>;
  readonly elementAXObjects: Map<Schema, Set<string>>;
};

const { AXObjectRoles, AXObjects, elementAXObjects }: ObjectTables = createRequire(import.meta.url)(
  'axobject-query',
);

const lines: unknown[][] = [];
const attributesOf = (schema: Schema) =>
  (schema.attributes ?? []).map(({ name, value }) => [name, value ?? null]);
for (const [name, element] of dom.entries()) {
  lines.push(['dom', name, element.reserved === true]);
}
for (const name of aria.keys()) {
  const property = aria.get(name);
  lines.push(['aria', name, property?.type, property?.values ?? []]);
}
for (const name of roles.keys()) {
  const role = roles.get(name);
  if (role === undefined) continue;
  const widget = role.superClass.some((classes) => classes.includes('widget'));
  lines.push([
    'role',
    name,
    role.abstract,
    widget,
    Object.keys(role.requiredProps),
    Object.keys(role.props),
  ]);
}
for (const [schema, names] of elementRoles.entries()) {
  lines.push(['element-role', schema.name, attributesOf(schema), [...names]]);
}
for (const [schema, names] of elementAXObjects.entries()) {
  lines.push(['ax-element', schema.name, attributesOf(schema), [...names]]);
}
for (const [name, object] of AXObjects.entries()) {
  lines.push(['ax', name, object.type]);
}
for (const [name, objectRoles] of AXObjectRoles.entries()) {
  lines.push(['ax-roles', name, [...objectRoles].map((role) => role.name)]);
}
for (const [role, elements] of roleElements.entries()) {
  const tags = [...elements].map((tag: Schema) => [
    tag.name,
    tag.attributes === undefined ? null : attributesOf(tag),
  ]);
  lines.push(['role-element', role, tags]);
}
process.stdout.write(lines.map((line) => JSON.stringify(line)).join('\n') + '\n');
