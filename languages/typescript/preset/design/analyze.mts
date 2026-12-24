import type { Finding } from '../../../../shared/values/findings.mts';
import type { DesignFacts } from './design-types.mts';
import { takeProjectProgram } from '../unused-api/program.mts';
import { type TypedPlan, engineAnswer, runTypedPlan } from '../unused-api/engine/typed-plans.mts';
import { isUnanswered } from '../../../../shared/engine/notices/notice-scope.mts';
import {
  MODELLED_DESIGN_RULES,
  createContext,
  loadPackages,
  readHeadPolicy,
  readLayout,
  sharedFactFindings,
} from './typed/views.mts';
import { engineDesignPart } from './engine/engine-facts.mts';
import { designFacts } from './facts.mts';
import { outsideImporters } from './model/outside-importers.mts';
import { withCallFacts } from './model/call-facts.mts';
import { withModelDepth } from './model/model-facts.mts';

type Request = { projectRoot: string; configPath: string; environment: NodeJS.ProcessEnv };

function modelInputs(request: Request) {
  const layout = readLayout(request.environment);
  const packagesInfo = loadPackages(request.projectRoot, layout);
  const { frameworks } = readHeadPolicy(request.environment);
  return { ...request, layout, packagesInfo, frameworks };
}

function designFactsPlan(inputs: ReturnType<typeof modelInputs>): TypedPlan<DesignFacts> {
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

export function projectDesignFacts(request: Request): DesignFacts {
  return runTypedPlan(designFactsPlan(modelInputs(request)), request.environment);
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

export function analyzeDesignSignals(request: Request & { analyzerName: string }): Finding[] {
  return runTypedPlan(designPlan(request), request.environment);
}
