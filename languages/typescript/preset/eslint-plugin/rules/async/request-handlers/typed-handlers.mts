import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';

type Role = 'request' | 'response' | 'handler';
export type FrameworkTypes = {
  readonly named: ReadonlyMap<string, string>;
  readonly namespaces: ReadonlyMap<string, string>;
};
type FunctionNode =
  TSESTree.FunctionDeclaration | TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression;

const MODULES = new Set(['express', 'fastify', 'next']);
const ROLES: ReadonlyMap<string, Role> = new Map<string, Role>([
  ['express.Request', 'request'],
  ['express.Response', 'response'],
  ['express.RequestHandler', 'handler'],
  ['express.ErrorRequestHandler', 'handler'],
  ['fastify.FastifyRequest', 'request'],
  ['fastify.FastifyReply', 'response'],
  ['next.NextApiRequest', 'request'],
  ['next.NextApiResponse', 'response'],
  ['next.NextApiHandler', 'handler'],
]);

export function frameworkTypes(program: TSESTree.Program): FrameworkTypes {
  const named = new Map<string, string>();
  const namespaces = new Map<string, string>();
  for (const statement of program.body) {
    if (
      statement.type !== AST_NODE_TYPES.ImportDeclaration ||
      !MODULES.has(statement.source.value)
    ) {
      continue;
    }
    const module = statement.source.value;
    for (const specifier of statement.specifiers) {
      if (specifier.type === AST_NODE_TYPES.ImportSpecifier) {
        named.set(specifier.local.name, `${module}.${nameOf(specifier.imported) ?? ''}`);
      } else {
        namespaces.set(specifier.local.name, module);
      }
    }
  }
  return { named, namespaces };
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

function rolesOf(types: FrameworkTypes, type: TSESTree.TypeNode | undefined): Role[] {
  if (type?.type === AST_NODE_TYPES.TSIntersectionType) {
    return type.types.flatMap((part) => rolesOf(types, part));
  }
  if (type?.type !== AST_NODE_TYPES.TSTypeReference) {
    return [];
  }
  const role = ROLES.get(typeName(types, type.typeName) ?? '');
  return role === undefined ? [] : [role];
}

function returnedFrom(fn: FunctionNode): FunctionNode | undefined {
  const parent = fn.parent;
  if (parent.type === AST_NODE_TYPES.ArrowFunctionExpression) {
    return parent;
  }
  if (parent.type !== AST_NODE_TYPES.ReturnStatement) {
    return undefined;
  }
  let owner: TSESTree.Node | undefined = parent.parent;
  while (owner !== undefined) {
    if (
      owner.type === AST_NODE_TYPES.FunctionDeclaration ||
      owner.type === AST_NODE_TYPES.FunctionExpression ||
      owner.type === AST_NODE_TYPES.ArrowFunctionExpression
    ) {
      return owner;
    }
    owner = owner.parent;
  }
  return undefined;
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
    (roles.has('request') && roles.has('response')) ||
    rolesOf(types, declaredType(fn)).includes('handler')
  );
}
