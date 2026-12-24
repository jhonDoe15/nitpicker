import { mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { callUntyped, type JavaPolicy } from '../typed/java-values.mts';
import { textsOf } from '../../../../shared/values/readers.mts';
import { kotlinFormatAdvice } from './style/kotlin-format-advice.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { kotlinGradleArguments, kotlinStyleFile, resolveKotlinTools } from './kotlin-tools.mts';

type KotlinRun = {
  readonly advice: unknown;
  readonly withArguments: <Result>(run: (args: string[]) => Result) => Result;
};

const trackPath: (file: string) => string = trackTemporaryPath;
const untrackPath: (file: string) => void = untrackTemporaryPath;

const STYLE_FILE = 'style.json';

function kotlinOptions(policy: JavaPolicy) {
  return {
    formatter: policy['kotlinFormatter'],
    detektConfig: policy['kotlinDetektConfig'],
    snapshot: policy.snapshot,
    conventions: policy.conventions,
    policyRoot: policy.policyRoot,
    toolPrecedence: policy['toolPrecedence'],
  };
}

function withStyleFile<Result>(style: unknown, use: (file: string | undefined) => Result): Result {
  if (style === undefined) {
    return use(undefined);
  }
  const directory = trackPath(
    mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-kotlin-style-')),
  );
  try {
    const file = path.join(directory, STYLE_FILE);
    writeFileSync(file, JSON.stringify(style));
    return use(file);
  } finally {
    removeQuietly(directory);
    untrackPath(directory);
  }
}

export function resolveKotlinRun(
  projectRoot: string,
  policy: JavaPolicy = {},
): KotlinRun | undefined {
  if (policy.preset !== 'kotlin') {
    return undefined;
  }
  const options = kotlinOptions(policy);
  const tools = callUntyped(resolveKotlinTools, projectRoot, options);
  return {
    advice: callUntyped(kotlinFormatAdvice, tools),
    withArguments: (run) =>
      withStyleFile(callUntyped(kotlinStyleFile, tools, options.conventions ?? {}), (styleFile) =>
        run(
          textsOf(
            callUntyped(kotlinGradleArguments, projectRoot, { ...options, styleFile }, tools),
          ),
        ),
      ),
  };
}
