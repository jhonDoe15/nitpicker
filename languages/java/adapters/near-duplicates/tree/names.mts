import type { Node } from 'web-tree-sitter';
import { depthFirst } from '../../../../../shared/traversal.mts';
import type { ClassScope, Names, ShapeNode, Unstable } from '../jvm-types.mts';
import {
  annotatedRest,
  codeChildren,
  declaredClasses,
  field,
  present,
  required,
  fileScopeOf,
} from './nodes.mts';

const DECLARING = new Set([
  'formal_parameter',
  'catch_formal_parameter',
  'variable_declarator',
  'enhanced_for_statement',
  'resource',
  'type_pattern',
  'instanceof_expression',
  'record_pattern_component',
]);

function identifierTexts(node: Node): string[] {
  return codeChildren(node)
    .filter((child) => child.type === 'identifier')
    .map(({ text }) => text);
}

function lambdaNames(node: Node): string[] {
  const parameters = required(node, 'parameters');
  return parameters.type === 'identifier' ? [parameters.text] : identifierTexts(parameters);
}

function declaredNames(node: Node): string[] {
  if (node.type === 'spread_parameter') {
    return codeChildren(node)
      .filter((child) => child.type === 'variable_declarator')
      .map((declarator) => required(declarator, 'name').text);
  }
  if (node.type === 'ERROR') {
    const rest = annotatedRest(node);
    return rest === undefined ? [] : [rest.name];
  }
  if (node.type === 'lambda_expression') {
    return lambdaNames(node);
  }
  if (node.type === 'type_pattern') {
    return identifierTexts(node);
  }
  const name = DECLARING.has(node.type) ? field(node, 'name') : undefined;
  return name === undefined ? [] : [name.text];
}

export function boundNames(root: Node): Set<string> {
  return new Set([...depthFirst(root, codeChildren)].flatMap(declaredNames));
}

const IMPORT_PREFIX = /^import\s+(static\s+)?/u;

function importEntries(declaration: Node): [string, string][] {
  const text = declaration.text
    .replace(IMPORT_PREFIX, '')
    .replace(/;$/u, '')
    .replaceAll(/\s+/gu, '');
  if (text.endsWith('.*')) {
    return [];
  }
  const simple = text.slice(text.lastIndexOf('.') + 1);
  const isStatic = /^import\s+static\s/u.test(declaration.text);
  return isStatic
    ? [
        [simple, text],
        [`#${simple}()`, text],
      ]
    : [[simple, text]];
}

function importsOf(program: Node): Map<string, string> {
  return new Map(
    codeChildren(program)
      .filter((child) => child.type === 'import_declaration')
      .flatMap(importEntries),
  );
}

function packageOf(program: Node): string {
  const declaration = codeChildren(program).find((child) => child.type === 'package_declaration');
  return declaration === undefined
    ? ''
    : present(codeChildren(declaration)[0]).text.replaceAll(/\s+/gu, '');
}

const CLASS_DECLARATIONS = new Set([
  'class_declaration',
  'interface_declaration',
  'enum_declaration',
  'record_declaration',
  'annotation_type_declaration',
]);

function starsOf(program: Node): string[] {
  return codeChildren(program)
    .filter((child) => child.type === 'import_declaration' && /\.\*\s*;?$/u.test(child.text))
    .map((child) => child.text.replace(IMPORT_PREFIX, '').replace(/\.\*\s*;?$/u, ''))
    .map((text) => text.replaceAll(/\s+/gu, ''));
}

export const fileScope = fileScopeOf({
  imports: importsOf,
  packageName: packageOf,
  stars: starsOf,
  classes: (program) =>
    declaredClasses(
      program,
      (node) => CLASS_DECLARATIONS.has(node.type),
      (node) => field(node, 'name')?.text,
    ),
});

function declaredFields(members: readonly Node[]): { names: string[]; isVolatile: boolean }[] {
  return members
    .filter(
      (member) => member.type === 'field_declaration' || member.type === 'constant_declaration',
    )
    .map((member) => ({
      names: member
        .childrenForFieldName('declarator')
        .map((declarator) => required(declarator, 'name').text),
      isVolatile: codeChildren(member).some(
        (child) => child.type === 'modifiers' && /\bvolatile\b/u.test(child.text),
      ),
    }));
}

type MemberNames = { fields: string[]; methods: string[]; unstable: string[] };

function memberNames(body: Node): MemberNames {
  const members = codeChildren(body);
  const declared = declaredFields(members);
  const fieldNames = declared.flatMap(({ names }) => names);
  const unstable = declared.filter(({ isVolatile }) => isVolatile).flatMap(({ names }) => names);
  const constants = members
    .filter((member) => member.type === 'enum_constant')
    .map((member) => required(member, 'name').text);
  const methods = members
    .filter((member) => member.type === 'method_declaration')
    .map((member) => required(member, 'name').text);
  return { fields: [...fieldNames, ...constants], methods, unstable };
}

export function classScope(
  outer: ClassScope,
  { qualifier, body }: { qualifier: string; body: Node },
): ClassScope {
  const none: MemberNames = { fields: [], methods: [], unstable: [] };
  const { fields, methods, unstable } = memberNames(body);
  const enumBody =
    body.type === 'enum_body'
      ? codeChildren(body).find((child) => child.type === 'enum_body_declarations')
      : undefined;
  const extra = enumBody === undefined ? none : memberNames(enumBody);
  const own = new Set([...fields, ...extra.fields]);
  return {
    unstable: new Set([
      ...[...outer.unstable].filter((name) => !own.has(name)),
      ...unstable,
      ...extra.unstable,
    ]),
    fields: new Map([
      ...outer.fields,
      ...[...fields, ...extra.fields].map((name): [string, string] => [
        name,
        `${qualifier}#${name}`,
      ]),
    ]),
    methods: new Map([
      ...outer.methods,
      ...[...methods, ...extra.methods].map((name): [string, string] => [
        name,
        `${qualifier}#${name}()`,
      ]),
    ]),
  };
}

export const EMPTY_CLASS_SCOPE: ClassScope = Object.freeze({
  fields: new Map<string, string>(),
  methods: new Map<string, string>(),
  unstable: new Set<string>(),
});

export function nameNode(text: string, { bound, scope, file }: Names): ShapeNode {
  if (bound.has(text)) {
    return { kind: 'name', children: [], binding: 'bound', value: text, text };
  }
  const value = scope.fields.get(text) ?? file.imported.get(text) ?? text;
  const unstable: Unstable = scope.unstable.has(text) ? { unstable: true } : {};
  return { kind: 'name', children: [], binding: 'free', value, text, ...unstable };
}

const QUALIFIED_TYPE = /^(?!(?:this|super)\.)(?<root>[a-z]\w*)(?:\.[a-z][a-z\d_]*)+\.[A-Z]\w*$/u;

export function qualifiedType(written: string, { bound, scope }: Names): string | undefined {
  const name = written.replaceAll(/\s+/gu, '');
  const root = QUALIFIED_TYPE.exec(name)?.groups?.['root'];
  return root === undefined || bound.has(root) || scope.fields.has(root) ? undefined : name;
}

export function methodNode(
  text: string,
  { scope, file }: Pick<Names, 'scope' | 'file'>,
): ShapeNode {
  return {
    kind: 'name',
    children: [],
    binding: 'free',
    value: scope.methods.get(text) ?? file.imported.get(`#${text}()`) ?? `#${text}()`,
    text,
  };
}
