import { describe, expect, it } from 'vitest';
import { reactPlugins, testingLibraryPlugin } from '../../../eslint-config/react/react-plugins.mts';
import { accessibilityHints } from '../../../eslint-config/react/rules/accessibility/accessibility-rules.mts';
import { reactXHints } from '../../../eslint-config/react/rules/third-party-rules.mts';
import { withHint, withoutFixes, withReportFilter } from '../../../eslint-config/rule-hints.mts';
import { upgradeNote } from '../../../dependency-versions/upgrade-note.mts';
import { replayedByEngine } from '../engine-replay.mts';
import {
  PLAIN_REPLAY,
  type ReplayGiven,
  replayDecorationOf,
  withReplayDecoration,
} from './replay-decoration.mts';

const none: ReplayGiven = { options: [], settings: {} };
const plain = { meta: {}, create: () => ({}) };

function decorationOf(plugin: string, name: string, given: ReplayGiven = none) {
  const rules: Readonly<Record<string, unknown>> = reactPlugins[plugin]?.rules ?? {};
  return replayDecorationOf(rules[name], given);
}

describe('replay decorations', () => {
  it('are recorded by the engine replay and carried by hint and fix wrappers', () => {
    const replayed = replayedByEngine('react-x/purity', plain);

    expect(replayDecorationOf(replayed, none)).toEqual(PLAIN_REPLAY);
    expect(replayDecorationOf(withoutFixes(withHint(replayed, ' One.')), none)).toEqual({
      suffixes: [' One.'],
      holds: 'no-conditions',
    });
    expect(replayDecorationOf(withHint(withHint(replayed, ' One.'), ' Two.'), none)).toEqual({
      suffixes: [' One.', ' Two.'],
      holds: 'no-conditions',
    });
  });

  it('are absent for a rule that runs as itself, or behind a wrapper that does not record one', () => {
    expect(replayDecorationOf(withHint(plain, ' One.'), none)).toBe(undefined);
    const filtered = withReportFilter(replayedByEngine('react-x/purity', plain), () => (d) => d);

    expect(replayDecorationOf(filtered, none)).toBe(undefined);
    expect(replayDecorationOf(undefined, none)).toBe(undefined);
    expect(
      replayDecorationOf(
        withReplayDecoration({}, () => undefined),
        none,
      ),
    ).toBe(undefined);
  });

  it('give the preset hint of a jsx-a11y and a react-x rule the engine runs', () => {
    expect(decorationOf('jsx-a11y', 'click-events-have-key-events')).toEqual({
      suffixes: [accessibilityHints['click-events-have-key-events']],
      holds: 'no-conditions',
    });
    expect(decorationOf('react-x', 'no-array-index-key')).toEqual({
      suffixes: [reactXHints['no-array-index-key']],
      holds: 'no-conditions',
    });
  });

  it('add the upgrade note where the project is on an older React', () => {
    const older = { options: [], settings: { 'react-x': { version: '18.2.0' } } };

    expect(decorationOf('react-x', 'no-forward-ref', older)).toEqual({
      suffixes: [reactXHints['no-forward-ref'], upgradeNote('react', 19)],
      holds: 'no-conditions',
    });
    expect(decorationOf('react-x', 'no-forward-ref')).toEqual({
      suffixes: [reactXHints['no-forward-ref']],
      holds: 'no-conditions',
    });
  });

  it('hold the React line for the rules whose rows depend on it, and leave unread versions to the plugin', () => {
    const given = (version: unknown) => ({ options: [], settings: { 'react-x': { version } } });

    expect(decorationOf('react-x', 'no-unstable-context-value', given('18.3.1'))).toEqual({
      suffixes: [reactXHints['no-unstable-context-value']],
      holds: 'react-before-19',
    });
    expect(decorationOf('react-x', 'no-unstable-context-value', given('19.1.0'))).toEqual({
      suffixes: [reactXHints['no-unstable-context-value']],
      holds: 'react-19',
    });
    expect(decorationOf('react-x', 'no-unstable-context-value', given(19))).toBe(undefined);
    expect(
      decorationOf('react-x', 'no-unstable-default-props', {
        options: [{ safeDefaultProps: ['x'] }],
        settings: { 'react-x': { version: '19.1.0' } },
      }),
    ).toBe(undefined);
  });

  it('leave react-hooks rules with options or effect hook settings to the plugin', () => {
    const hint = ' An exception fits only when a dependency is deliberately left out.';

    expect(decorationOf('react-hooks', 'exhaustive-deps')).toEqual({
      suffixes: [hint],
      holds: 'no-conditions',
    });
    expect(decorationOf('react-hooks', 'exhaustive-deps', { options: [{}], settings: {} })).toBe(
      undefined,
    );
    expect(
      decorationOf('react-hooks', 'exhaustive-deps', {
        options: [],
        settings: { 'react-hooks': { additionalEffectHooks: 'useMine' } },
      }),
    ).toBe(undefined);
  });

  it('read the testing-library hint of the current policy', () => {
    const decoration = replayDecorationOf(testingLibraryPlugin.rules['await-async-utils'], none);

    expect(decoration?.suffixes).toEqual(['. Await it: `await waitFor(...)`.']);
  });
});
