import { Linter, type Rule } from 'eslint';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../../../shared/values/readers.mts';
import {
  withReplayDecoration,
  replayDecorationOf,
  PLAIN_REPLAY,
} from '../../../../eslint-plugin/replay/decorations/replay-decoration.mts';
import { upgradeNote } from '../../../../dependency-versions/upgrade-note.mts';
import { untilReactUpgrade } from './until-upgrade.mts';

const REACT_SETTINGS = 'react-x';
const note = upgradeNote('react', 18);

function seenVersion(context: Rule.RuleContext): string {
  return String(fieldOf(context.settings[REACT_SETTINGS], 'version'));
}

const idRule: Rule.RuleModule = {
  meta: { type: 'problem', schema: [], messages: { seen: 'Seen {{version}}.' } },
  create: (context) => ({
    Program(node) {
      context.report({ node, messageId: 'seen', data: { version: seenVersion(context) } });
    },
  }),
};

const textRule: Rule.RuleModule = {
  create: (context) => ({
    Program(node) {
      context.report({ node, message: `Text ${seenVersion(context)}.` });
    },
  }),
};

const bareRule: Rule.RuleModule = {
  create: (context) => ({
    Program(node) {
      const descriptor: object = { node };
      Reflect.apply(context.report.bind(context), undefined, [descriptor]);
    },
  }),
};

function config(
  rule: Rule.RuleModule,
  settings: Readonly<Record<string, unknown>>,
): Linter.Config[] {
  return [{ settings, plugins: { demo: { rules: { rule } } }, rules: { 'demo/rule': 'error' } }];
}

function messagesOf(rule: Rule.RuleModule, settings: Readonly<Record<string, unknown>>): string[] {
  return new Linter()
    .verify('foo;', config(untilReactUpgrade(rule, 18), settings))
    .map((message) => message.message);
}

describe('untilReactUpgrade', () => {
  it('adds the note to messages reported by id and shows the rule the raised version', () => {
    expect(messagesOf(idRule, { [REACT_SETTINGS]: { version: '17.0.2' } })).toEqual([
      `Seen 18.0.0.${note}`,
    ]);
  });

  it('adds the note to messages reported as text', () => {
    expect(messagesOf(textRule, { [REACT_SETTINGS]: { version: '16.8.0' } })).toEqual([
      `Text 18.0.0.${note}`,
    ]);
  });

  it('passes a report that names neither a message nor an id on unchanged', () => {
    expect(() => messagesOf(bareRule, { [REACT_SETTINGS]: { version: '17.0.0' } })).toThrow(
      'Missing `message` property in report() call; add a message that describes the linting problem.',
    );
  });

  it('keeps the original messages and settings when React is new enough', () => {
    expect(messagesOf(idRule, { [REACT_SETTINGS]: { version: '18.3.1' } })).toEqual([
      'Seen 18.3.1.',
    ]);
  });

  it('keeps the original settings when no version is known', () => {
    expect(messagesOf(textRule, {})).toEqual(['Text undefined.']);
  });

  it('wraps a rule that declares no messages', () => {
    const wrapped = untilReactUpgrade(textRule, 18);

    expect(wrapped.meta?.messages).toEqual({});
  });

  it('declares a noted copy of every message', () => {
    const wrapped = untilReactUpgrade(idRule, 18);

    expect(wrapped.meta?.messages).toEqual({
      seen: 'Seen {{version}}.',
      seenUntilUpgrade: `Seen {{version}}.${note}`,
    });
  });

  it('reuses the raised settings for every file of the same run', () => {
    const wrapped = untilReactUpgrade(idRule, 18);
    const linter = new Linter();
    const settings = { [REACT_SETTINGS]: { version: '17.0.0' } };
    const run = () =>
      linter.verify('foo;', config(wrapped, settings)).map((message) => message.message);

    expect(run()).toEqual(run());
  });

  it('gives the replay decoration of the wrapped rule, with the note when React is raised', () => {
    const replayable = withReplayDecoration({ ...idRule }, () => PLAIN_REPLAY);
    const decorationFor = (rule: Rule.RuleModule, version: string) =>
      replayDecorationOf(untilReactUpgrade(rule, 18), {
        options: [],
        settings: { [REACT_SETTINGS]: { version } },
      });

    expect([
      decorationFor(replayable, '17.0.0'),
      decorationFor(replayable, '18.3.1'),
      decorationFor(idRule, '17.0.0'),
      decorationFor(idRule, '18.3.1'),
    ]).toEqual([{ ...PLAIN_REPLAY, suffixes: [note] }, PLAIN_REPLAY, undefined, undefined]);
  });
});
