import { writeFileSync } from 'node:fs';
import { engineLaunch } from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import { runStepsTogether } from '../../../../shared/engine/module/engine-steps.mts';
import { ERROR_PRONE_SKIPPED } from '../../adapters/reporting/skips/skipped-tools.mts';
import { javaHomeOf } from '../../builds/errorprone/errorprone-engine.mts';
import {
  errorProneFamilies as engineFamilies,
  type ErrorProneFamilies,
} from '../../builds/errorprone/steps/error-prone-steps.mts';
import { type Modular, isModular } from '../compile-sets/compile-sets.mts';
import { javaFiles } from '../lint/java-files.mts';
import {
  type ErrorProneContext,
  finishErrorProne,
  prepareErrorProne,
} from './maven-errorprone.mts';
import { isNoFittingJdk, skipWithoutJdk } from '../jdk/maven-jdk.mts';
import { walkedRoots } from '../generated/walked-roots.mts';

const NONE: ErrorProneFamilies = { families: [], finish: () => undefined };

function passOf(context: ErrorProneContext, modular: Modular): ErrorProneFamilies {
  const prepared = prepareErrorProne(context, modular);
  if (prepared.argumentFiles.length === 0) {
    writeFileSync(prepared.report, '[]\n');
    return NONE;
  }
  const { reportDir, environment } = context;
  const { argumentFiles, java } = prepared;
  const engine = engineFamilies(
    { reportDir, argumentFiles, javaHome: javaHomeOf(java) },
    environment,
  );
  return {
    families: engine.families,
    finish: () => {
      engine.finish();
      finishErrorProne(context, prepared);
    },
  };
}

function retriedOnClassPath<T>(error: unknown, modular: boolean, retry: () => T): T {
  if (!modular || isNoFittingJdk(error)) {
    throw error;
  }
  return retry();
}

function created(context: ErrorProneContext, modular: boolean): ErrorProneFamilies {
  try {
    return passOf(context, modular);
  } catch (error) {
    return retriedOnClassPath(error, modular, () => passOf(context, 'all'));
  }
}

function finishedAgain(context: ErrorProneContext): void {
  const again = passOf(context, 'all');
  runStepsTogether(again.families, { launch: moduleLaunch(engineLaunch({}, 'detached')) });
  again.finish();
}

/**
 * `runErrorProne` as families for a module's engine round: the engine step of each source set is one family, and
 * `finish`, run once every family has run, writes their rows and runs Error Prone's own compile for the sets the
 * engine handed back. A module whose own modules defeat the compile is tried again with every library on the class
 * path (as `runErrorProne` does), its sets then running together on their own.
 */
export function errorProneFamilies(context: ErrorProneContext): ErrorProneFamilies {
  const modular = isModular(javaFiles(walkedRoots(context.module, context.module.sourceRoots)));
  const skip = {
    reportDir: context.reportDir,
    file: ERROR_PRONE_SKIPPED,
    placeholders: { 'errorprone.json': '[]\n' },
  };
  let pass = NONE;
  skipWithoutJdk(skip, () => {
    pass = created(context, modular);
  });
  return {
    families: pass.families,
    finish: () => {
      skipWithoutJdk(skip, () => {
        try {
          pass.finish();
        } catch (error) {
          retriedOnClassPath(error, modular, () => {
            finishedAgain(context);
          });
        }
      });
    },
  };
}
