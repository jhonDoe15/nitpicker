import { mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';
import { type JavaPolicy } from '../typed/java-values.mts';
import { textConventions } from './style/kotlin-style-files.mts';
import { kotlinFormatAdvice } from './style/kotlin-format-advice.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { kotlinGradleArguments, kotlinStyleFile, resolveKotlinTools } from './kotlin-tools.mts';

export type KotlinRun = {
  readonly advice: unknown;
  readonly withArguments: <Result>(run: (args: string[]) => Result) => Result;
};

const STYLE_FILE = 'style.json';

function kotlinOptions(policy: JavaPolicy) {
  return {
    formatter: policy['kotlinFormatter'],
    detektConfig: policy['kotlinDetektConfig'],
    snapshot: policy.snapshot,
    conventions: textConventions(policy.conventions),
    policyRoot: policy.policyRoot,
    toolPrecedence: policy['toolPrecedence'],
  };
}

function withStyleFile<Result>(style: unknown, use: (file: string | undefined) => Result): Result {
  if (style === undefined) {
    return use(undefined);
  }
  const directory = trackTemporaryPath(
    mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-kotlin-style-')),
  );
  try {
    const file = path.join(directory, STYLE_FILE);
    writeFileSync(file, JSON.stringify(style));
    return use(file);
  } finally {
    removeQuietly(directory);
    untrackTemporaryPath(directory);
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
  const tools = resolveKotlinTools(projectRoot, options);
  return {
    advice: kotlinFormatAdvice(tools),
    withArguments: (run) =>
      withStyleFile(kotlinStyleFile(tools, options.conventions), (styleFile) =>
        run(kotlinGradleArguments(projectRoot, { ...options, styleFile }, tools)),
      ),
  };
}
