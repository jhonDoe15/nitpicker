import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { isFunctionNode } from '../../analysis/constant-resolution.mts';
import { leafItems } from '../../../../../../../shared/traversal.mts';

type Role = 'request' | 'response' | 'handler';
export type FrameworkTypes = {
  readonly named: ReadonlyMap<string, string>;
  readonly namespaces: ReadonlyMap<string, string>;
};
type FunctionNode =
  TSESTree.FunctionDeclaration | TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression;

const REQUEST = 'request';
const RESPONSE = 'response';
const HANDLER = 'handler';
const MODULES = new Set(['express', 'fastify', 'next']);
const ROLES: ReadonlyMap<string, Role> = new Map<string, Role>([
  ['express.Request', REQUEST],
  ['express.Response', RESPONSE],
  ['express.RequestHandler', HANDLER],
  ['express.ErrorRequestHandler', HANDLER],
  ['fastify.FastifyRequest', REQUEST],
  ['fastify.FastifyReply', RESPONSE],
  ['next.NextApiRequest', REQUEST],
  ['next.NextApiResponse', RESPONSE],
  ['next.NextApiHandler', HANDLER],
]);

type Imported = { readonly local: string; readonly name: string; readonly whole: boolean };

function importedFrom(statement: TSESTree.ProgramStatement): Imported[] {
  if (statement.type !== AST_NODE_TYPES.ImportDeclaration || !MODULES.has(statement.source.value)) {
    return [];
  }
  const module = statement.source.value;
  return statement.specifiers.map((specifier) =>
    specifier.type === AST_NODE_TYPES.ImportSpecifier
      ? {
          local: specifier.local.name,
          name: `${module}.${nameOf(specifier.imported) ?? ''}`,
          whole: false,
        }
      : { local: specifier.local.name, name: module, whole: true },
  );
}

export function frameworkTypes(program: TSESTree.Program): FrameworkTypes {
  const imported = program.body.flatMap((statement) => importedFrom(statement));
  function named(whole: boolean): Map<string, string> {
    return new Map(
      imported.filter((each) => each.whole === whole).map((each) => [each.local, each.name]),
    );
  }
  return { named: named(false), namespaces: named(true) };
}

function typeName(types: FrameworkTypes, name: TSESTree.EntityName): string | undefined {
  if (name.type === AST_NODE_TYPES.Identifier) {
    return types.named.get(name.name);
  }
  if (
    name.type !== AST_NODE_TYPES.TSQualifiedName ||
    name.left.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  const module = types.namespaces.get(name.left.name);
  return module === undefined ? undefined : `${module}.${name.right.name}`;
}

function intersected(type: TSESTree.TypeNode): TSESTree.TypeNode[] | undefined {
  return type.type === AST_NODE_TYPES.TSIntersectionType ? type.types : undefined;
}

function rolesOf(types: FrameworkTypes, type: TSESTree.TypeNode | undefined): Role[] {
  const parts = type === undefined ? [] : leafItems(type, intersected);
  return parts.flatMap((part) => {
    const name =
      part.type === AST_NODE_TYPES.TSTypeReference ? typeName(types, part.typeName) : undefined;
    const role = ROLES.get(name ?? '');
    return role === undefined ? [] : [role];
  });
}

function returnedFrom(fn: FunctionNode): FunctionNode | undefined {
  const parent = fn.parent;
  if (parent.type === AST_NODE_TYPES.ArrowFunctionExpression) {
    return parent;
  }
  return parent.type === AST_NODE_TYPES.ReturnStatement
    ? ancestorsOf(parent).find(isFunctionNode)
    : undefined;
}

function wrappingType(parent: TSESTree.Node): TSESTree.TypeNode | undefined {
  return parent.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    parent.type === AST_NODE_TYPES.TSAsExpression
    ? parent.typeAnnotation
    : undefined;
}

function declaredType(fn: FunctionNode): TSESTree.TypeNode | undefined {
  const parent = fn.parent;
  if (parent.type === AST_NODE_TYPES.VariableDeclarator) {
    return parent.id.typeAnnotation?.typeAnnotation;
  }
  if (parent.type === AST_NODE_TYPES.PropertyDefinition) {
    return parent.typeAnnotation?.typeAnnotation;
  }
  return wrappingType(parent) ?? returnedFrom(fn)?.returnType?.typeAnnotation;
}

export function isTypedHandler(types: FrameworkTypes, fn: FunctionNode): boolean {
  if (types.named.size === 0 && types.namespaces.size === 0) {
    return false;
  }
  const roles = new Set(
    fn.params.flatMap((param) =>
      'typeAnnotation' in param ? rolesOf(types, param.typeAnnotation?.typeAnnotation) : [],
    ),
  );
  return (
    (roles.has(REQUEST) && roles.has(RESPONSE)) ||
    rolesOf(types, declaredType(fn)).includes(HANDLER)
  );
}
