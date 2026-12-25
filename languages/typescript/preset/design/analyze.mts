import type { Finding } from '../../../../shared/values/findings.mts';
import type { DesignFacts } from './design-types.mts';
import { takeProjectProgram } from '../unused-api/program.mts';
import { type TypedPlan, engineAnswer } from '../unused-api/engine/typed-plans.mts';
import { isUnanswered } from '../../../../shared/engine/notices/notice-scope.mts';
import { MODELLED_DESIGN_RULES } from '../../../../shared/project-rules/design/design-rules.mts';
import { createContext } from '../unused-api/context.mts';
import { loadPackages } from '../unused-api/workspace/packages.mts';
import { readHeadPolicy, readLayout } from '../head-policy.mts';
import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import { engineDesignPart } from './engine/engine-facts.mts';
import { designFacts } from './facts.mts';
import { outsideImporters } from './model/outside-importers.mts';
import { withCallFacts } from './model/call-facts.mts';
import { withModelDepth } from './model/model-facts.mts';

type Request = { projectRoot: string; configPath: string; environment: NodeJS.ProcessEnv };

type ModelInputs = Request & {
  layout: ReturnType<typeof readLayout>;
  packagesInfo: ReturnType<typeof loadPackages>;
  frameworks: ReturnType<typeof readHeadPolicy>['frameworks'];
};

export function modelInputs(request: Request): ModelInputs {
  const layout = readLayout(request.environment);
  const packagesInfo = loadPackages(request.projectRoot, layout);
  const { frameworks } = readHeadPolicy(request.environment);
  return { ...request, layout, packagesInfo, frameworks };
}

export function designFactsPlan(inputs: ModelInputs): TypedPlan<DesignFacts> {
  const { projectRoot, configPath, packagesInfo, layout, frameworks } = inputs;
  const request = { projectRoot, configPath, packagesInfo, layout };
  const engine = engineDesignPart(inputs);
  return {
    part: engine?.part,
    finish(result) {
      if (isUnanswered(result)) {
        return { modules: [], types: [], callables: [] };
      }
      const fromEngine = engineAnswer(engine, result);
      if (fromEngine !== undefined) {
        return fromEngine;
      }
      const program = takeProjectProgram(request);
      const context = createContext({ program, projectRoot, layout, packagesInfo });
      return designFacts({ context, layout, packagesInfo, frameworks, projectRoot });
    },
  };
}

export function designPlan(request: Request & { analyzerName: string }): TypedPlan<Finding[]> {
  const inputs = modelInputs(request);
  const { layout } = inputs;
  const facts = designFactsPlan(inputs);
  const model = { ...inputs, importers: outsideImporters(inputs) };
  return {
    part: facts.part,
    finish: (result) =>
      sharedFactFindings(withCallFacts(withModelDepth(facts.finish(result), model), model), {
        language: layout.javascript ? 'javascript' : 'typescript',
        analyzerName: request.analyzerName,
        policy: readHeadPolicy(request.environment),
        rules: MODELLED_DESIGN_RULES,
      }),
  };
}
