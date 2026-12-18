import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { engineWriting, spotbugsPlanIn } from '../../test-support/engine-writing.mts';
import { SPOTBUGS_ENGINE_SARIF, startSpotbugsOnEngine } from '../spotbugs-engine.mts';
import { ON_ENGINE, STRING_CONCATENATION } from '../spotbugs-patterns.mts';
import { PLACED } from '../spotbugs-placed.mts';
import { spotbugsResultOf } from './spotbugs-results.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-concatenation-');
const METHOD = 'p.A.joined(List)';

/** A string built with + in a loop, as the engine reports it: at the method, priority 2. */
const CONCATENATED = {
  file: '/src/p/A.java',
  rule: STRING_CONCATENATION,
  line: 9,
  message: `${METHOD} concatenates strings using + in a loop`,
  symbol: `function:${METHOD}`,
  priority: 2,
  arguments: [METHOD],
};

/** The first message the engine's expected SpotBugs rows give each pattern. */
function engineMessages(): Map<string, string> {
  const expected = new URL('../../../../../engine/tests/expected/spotbugs.json', import.meta.url);
  const rows = listOf(parseJson(readFileSync(expected, 'utf8'))).map(listOf);
  const messages = new Map<string, string>();
  for (const [, rule, , message] of rows) {
    if (!messages.has(String(rule))) {
      messages.set(String(rule), String(message));
    }
  }
  return messages;
}

function unreadable(rule: string, message: string): boolean {
  try {
    spotbugsResultOf({ file: '/src/p/A.java', rule, line: 1, message, symbol: undefined });
    return false;
  } catch {
    return true;
  }
}

describe('the engine findings of strings concatenated in a loop', () => {
  it('are written at the method, as SpotBugs reports them', () => {
    const result = spotbugsResultOf(CONCATENATED);

    expect(result.level).toBe('note');
    expect(result.message.text).toBe('Method concatenates strings using + in a loop');
    expect(result.locations[0].physicalLocation).toStrictEqual({
      artifactLocation: { uri: 'p/A.java' },
      region: { startLine: 9 },
    });
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'joined(List)',
      kind: 'function',
      fullyQualifiedName: METHOD,
    });
  });

  it('keep the engine report instead of making SpotBugs run every pattern again', () => {
    const plan = spotbugsPlanIn(projectWith({}));

    const start = startSpotbugsOnEngine(
      plan,
      { NITPICKER_ENGINE: process.execPath },
      { run: engineWriting({ findings: [CONCATENATED] }) },
    );

    expect(start?.finish()).toBe(true);
    const sarif = parseJson(readFileSync(`${plan.reportDir}/${SPOTBUGS_ENGINE_SARIF}`, 'utf8'));
    const results = listOf(fieldOf(listOf(fieldOf(sarif, 'runs'))[0], 'results'));
    expect(results.map((result) => fieldOf(result, 'ruleId'))).toStrictEqual([
      STRING_CONCATENATION,
    ]);
  });
});

describe('the patterns the engine reports for nitpicker', () => {
  it('all have a reader, so no finding of theirs makes the engine step give up', () => {
    const messages = engineMessages();
    const reported = ON_ENGINE.filter((rule) => messages.has(rule));
    const unread = reported.filter(
      (rule) => !(rule in PLACED) && unreadable(rule, messages.get(rule) ?? ''),
    );

    expect(reported).toContain(STRING_CONCATENATION);
    expect(unread).toStrictEqual([]);
  });
});
