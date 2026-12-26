import path from 'node:path';
import type { Linter } from 'eslint';
import type { CaseOutcome, FailureMessageCase, Fixture } from './typed/case-types.mts';
import { linterIn } from './typed/harness-views.mts';
import { appendSentence } from '../../../../../shared/messages/exception-sentence.mts';
import { eslintRoute } from '../../../adapters/hints/eslint-routes.mts';
import { objectOf } from '../../../../../shared/values/readers.mts';
import { linterConfigs } from '../../eslint-config/typed/config-types.mts';
import { verifyOnEngine } from '../../eslint-plugin/test-support/engine-cases/asked/asked-lint.mts';
import { writeFiles } from '../../../../../core/test-support/temporary-roots.mts';
import { FIXTURE_ROOT } from './project/fixture-root.mts';

export function projectRelative(filename: string): string {
  return path.relative(FIXTURE_ROOT, path.resolve(FIXTURE_ROOT, filename));
}

const linter = linterIn(FIXTURE_ROOT);

export function lintFixture({ config, filename, code }: Fixture): Linter.LintMessage[] {
  const configs = linterConfigs([config].flat().flatMap((entry) => objectOf(entry) ?? []));
  const file = projectRelative(filename);
  writeFiles(FIXTURE_ROOT, { [file]: code });
  const absolute = path.join(FIXTURE_ROOT, file);
  return verifyOnEngine(linter, { code, config: configs, filename: absolute }).map((found) => ({
    ...found,
    message: found.message.replace(absolute, () => file),
  }));
}

export function failureMessagesFor({ config, filename, code }: Fixture): string[] {
  return lintFixture({ config, filename, code }).map((message) => message.message);
}

function routedMessagesFor({ config, filename, code }: Fixture): string[] {
  return lintFixture({ config, filename, code }).map((message) =>
    message.ruleId === null
      ? message.message
      : appendSentence(
          message.message,
          eslintRoute({ rule: message.ruleId, path: projectRelative(filename) }),
        ),
  );
}

export function checkFailureMessageCase({
  config,
  filename = 'src/fixture.ts',
  banned,
  allowed,
}: Pick<FailureMessageCase, 'banned' | 'allowed'> &
  Partial<Pick<FailureMessageCase, 'config' | 'filename'>>): CaseOutcome {
  const messages = routedMessagesFor({ config, filename, code: banned });
  if (messages.length === 0) {
    return { ok: false, reason: 'banned fixture produced no lint failure', messages };
  }
  const named = messages.some((message) => message.toLowerCase().includes(allowed.toLowerCase()));
  if (!named) {
    return {
      ok: false,
      reason: `no failure message names the allowed form "${allowed}"`,
      messages,
    };
  }
  return { ok: true, messages };
}
