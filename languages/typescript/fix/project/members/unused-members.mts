import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import { layoutOf, withProject } from '../model/project-model.mts';
import type {
  FixContext,
  Planned,
  Project,
  ProjectRecipe,
  ReplaceEdit,
} from '../typed/project-types.mts';
import { declined, replaceEdit } from '../edits/text-edits.mts';
import { verifyEdits } from '../edits/verify-edits.mts';
import { recordPlan } from '../plan/record-plan.mts';
import { collectTargets, unusedApiFindings, withSymbol } from '../typed/reuse-views.mts';
import { isReactProject } from '../../../preset/eslint-config/scope-support.mts';
import { collectReferences } from '../../../preset/unused-api/references/references.mts';
import { createContext } from '../../../preset/unused-api/context.mts';
import { exceptionMatcher } from '../../../../../shared/rules/exceptions.mts';
import { loadPackages } from '../../../preset/unused-api/workspace/packages.mts';
import { registerWrapperAliases } from '../../../preset/unused-api/syntax/declarations.mts';
import type {
  PlanResult,
  ToolFinding,
  UnusedRegistry,
  UnusedTarget,
} from '../typed/reuse-views.mts';

const ts = typescriptApi();

function registryOf(
  context: FixContext,
  project: Project,
): { readonly registry: UnusedRegistry; readonly findings: readonly ToolFinding[] } {
  const layout = layoutOf(context.inputs);
  const react = isReactProject({
    projectRoot: context.projectRoot,
    react: context.inputs?.headPolicy?.react ?? {},
  });
  const packagesInfo = loadPackages(context.projectRoot, layout);
  const shared = createContext({
    program: project.program,
    projectRoot: context.projectRoot,
    layout,
    packagesInfo,
  });
  const analysis = { ...shared, react };
  const registry = collectTargets(analysis);
  registerWrapperAliases(analysis, registry);
  collectReferences(analysis, registry);
  const isExcepted = exceptionMatcher(listOf(fieldOf(context.inputs?.headPolicy, 'exceptions')));
  return {
    registry,
    findings: unusedApiFindings(registry, {
      owned: analysis.owned,
      analyzerName: 'structure',
      isExcepted,
    }).flatMap(withSymbol),
  };
}

function variableValue(
  statement: TypeScript.Statement,
  name: string,
): TypeScript.Expression | undefined {
  const [only] = ts.isVariableStatement(statement) ? statement.declarationList.declarations : [];
  return only !== undefined && ts.isIdentifier(only.name) && only.name.text === name
    ? only.initializer
    : undefined;
}

function isNamedFunction(
  statement: TypeScript.Statement,
  name: string,
): statement is TypeScript.FunctionDeclaration {
  return ts.isFunctionDeclaration(statement) && statement.name?.text === name;
}

function functionNodeOf(
  sourceFile: TypeScript.SourceFile | undefined,
  name: string,
): TypeScript.FunctionLikeDeclaration | undefined {
  for (const statement of sourceFile?.statements ?? []) {
    if (isNamedFunction(statement, name)) {
      return statement;
    }
    const value = variableValue(statement, name);
    if (value !== undefined) {
      return ts.isArrowFunction(value) || ts.isFunctionExpression(value) ? value : undefined;
    }
  }
  return undefined;
}

function removeMember(project: Project, declaration: TypeScript.Node): ReplaceEdit {
  const sourceFile = declaration.getSourceFile();
  const { text } = sourceFile;
  const name = project.nameOf(sourceFile.fileName) ?? '';
  const first = declaration.getStart(sourceFile, true);
  const lineStart = text.lastIndexOf('\n', first - 1) + 1;
  if (text.slice(lineStart, first).trim() === '') {
    const end = text[declaration.end] === '\n' ? declaration.end + 1 : declaration.end;
    return replaceEdit(name, [lineStart, end], '');
  }
  const start = first - (text.slice(0, first).length - text.slice(0, first).trimEnd().length);
  return replaceEdit(name, [start, declaration.end], '');
}

function propertyText(name: TypeScript.Node): string {
  return ts.isStringLiteral(name) ? name.text : name.getText();
}

export function destructuringEdit(
  project: Project,
  { target, member }: { readonly target: UnusedTarget; readonly member: string },
): { readonly declined?: string; readonly edit?: ReplaceEdit } {
  const sourceFile = project.sourceFile(target.path);
  const fn = functionNodeOf(sourceFile, target.name);
  const patterns = (fn?.parameters ?? []).map(({ name }) => name).filter(ts.isObjectBindingPattern);
  for (const pattern of patterns) {
    const element = pattern.elements.find(
      ({ name, propertyName }) => propertyText(propertyName ?? name) === member,
    );
    if (element !== undefined) {
      const kept = pattern.elements
        .filter((each) => each !== element)
        .map((each) => each.getText());
      return kept.length === 0
        ? { declined: 'it is the only property' }
        : {
            edit: replaceEdit(
              target.path,
              [pattern.getStart(), pattern.end],
              `{ ${kept.join(', ')} }`,
            ),
          };
    }
  }
  return {};
}

function memberProblem(
  { declined: refused, edit }: ReturnType<typeof destructuringEdit>,
  untyped: boolean,
): string | undefined {
  if (refused !== undefined) {
    return refused;
  }
  return untyped && edit === undefined ? 'is not in a destructured parameter' : undefined;
}

export function planFinding(
  context: FixContext,
  project: Project,
  {
    target,
    member,
    memberDeclaration,
  }: {
    readonly target: UnusedTarget;
    readonly member: string;
    readonly memberDeclaration: TypeScript.Node;
  },
): Planned {
  const own = destructuringEdit(project, { target, member });
  const untyped = ts.isBindingElement(memberDeclaration);
  const problem = memberProblem(own, untyped);
  if (problem !== undefined) {
    return declined(`${target.name}.${member} ${problem}`);
  }
  const removal = untyped ? undefined : removeMember(project, memberDeclaration);
  if (![removal?.path ?? target.path, target.path].every((name) => context.accepts(name))) {
    return declined('the type sits in a file --fix does not cover');
  }
  const edits = [removal, own.edit].filter((edit) => edit !== undefined);
  const unsafe = verifyEdits(context, project, edits);
  return unsafe === undefined ? { edits } : declined(unsafe);
}

export function locatedMember(
  { targets }: { readonly targets: readonly UnusedTarget[] },
  finding: { readonly path: string; readonly symbol: string },
  kind: string,
): {
  readonly target: UnusedTarget;
  readonly member: string;
  readonly memberDeclaration: TypeScript.Node;
}[] {
  const target = targets.find(
    (candidate) =>
      finding.symbol.startsWith(`${candidate.name}.`) &&
      candidate.path === finding.path &&
      candidate.kind === kind,
  );
  if (target === undefined) {
    return [];
  }
  const member = finding.symbol.slice(target.name.length + 1);
  const memberDeclaration = target.members.get(member);
  return memberDeclaration === undefined ? [] : [{ target, member, memberDeclaration }];
}

function recipeFor(rule: string, kind: string): ProjectRecipe {
  return {
    id: `typescript-${rule}`,
    rules: [{ tool: 'structure', rule }],
    presets: ['typescript', 'javascript'],
    scope: 'project',
    safety: 'review',
    plan(context) {
      const changed = new Set(context.files.map(({ path }) => path));
      return withProject(context, (project) => {
        const { registry, findings } = registryOf(context, project);
        const result: PlanResult = { fixes: [], notes: [] };
        for (const finding of findings.filter(
          (found) => found.rule === rule && changed.has(found.path),
        )) {
          const line = Number(finding.location?.line);
          const at = { tool: finding.tool, rule, path: finding.path, line };
          for (const located of locatedMember(registry, finding, kind)) {
            const planned = planFinding(context, project, located);
            recordPlan(result, { planned, finding: at, rule });
          }
        }
        return result;
      });
    },
  };
}

export const unusedPropRecipe = recipeFor('unused-prop', 'component');
export const unusedOptionRecipe = recipeFor('unused-option', 'function');
