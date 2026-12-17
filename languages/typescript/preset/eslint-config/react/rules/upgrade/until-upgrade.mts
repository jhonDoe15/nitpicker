import type { Rule } from 'eslint';
import { fieldOf, fieldsOf } from '../../../../../../../shared/values/readers.mts';
import { majorOf } from '../../../../dependency-versions/detected-version.mts';
import { upgradeNote } from '../../../../dependency-versions/upgrade-note.mts';
import { withHintText, withReportFilter } from '../../../typed/rule-views.mts';
import {
  type Decorate,
  replayDecorationOf,
  withReplayDecoration,
} from '../../../../eslint-plugin/replay/decorations/replay-decoration.mts';

const REACT_PACKAGE = 'react';
const UPGRADE_MESSAGE_SUFFIX = 'UntilUpgrade';

type Settings = Rule.RuleContext['settings'];
type Messages = Readonly<Record<string, string>>;

const createContext: <Context extends object>(
  context: Context,
  properties: PropertyDescriptorMap,
) => Context = Object.create;

function settingsMajor(settings: Settings): number | undefined {
  const version = fieldOf(settings['react-x'], 'version');
  return typeof version === 'string' ? majorOf(version) : undefined;
}

function raisedSettings(cache: WeakMap<Settings, Settings>, settings: Settings, from: number) {
  const cached = cache.get(settings);
  if (cached !== undefined) {
    return cached;
  }
  const raised = {
    ...settings,
    'react-x': {
      ...fieldsOf(settings['react-x']),
      version: `${String(from)}.0.0`,
    },
  };
  cache.set(settings, raised);
  return raised;
}

function upgradeDecoration(rule: Rule.RuleModule, from: number, note: string): Decorate {
  const cache = new WeakMap<Settings, Settings>();
  return ({ options, settings }) => {
    const major = settingsMajor(settings);
    if (major === undefined || major >= from) {
      return replayDecorationOf(rule, { options, settings });
    }
    const decoration = replayDecorationOf(rule, {
      options,
      settings: raisedSettings(cache, settings, from),
    });
    return decoration === undefined
      ? undefined
      : { ...decoration, suffixes: [...decoration.suffixes, note] };
  };
}

function notedMessages(messages: Messages, note: string): Messages {
  return Object.fromEntries(
    Object.entries(messages).map(([id, text]) => [
      `${id}${UPGRADE_MESSAGE_SUFFIX}`,
      withHintText(text, note),
    ]),
  );
}

function notedDescriptor(descriptor: Rule.ReportDescriptor, note: string): Rule.ReportDescriptor {
  if ('messageId' in descriptor && typeof descriptor.messageId === 'string') {
    return { ...descriptor, messageId: `${descriptor.messageId}${UPGRADE_MESSAGE_SUFFIX}` };
  }
  return 'message' in descriptor && typeof descriptor.message === 'string'
    ? { ...descriptor, message: withHintText(descriptor.message, note) }
    : descriptor;
}

export function untilReactUpgrade(rule: Rule.RuleModule, from: number): Rule.RuleModule {
  const note = upgradeNote(REACT_PACKAGE, from);
  const messages = rule.meta?.messages ?? {};
  const cache = new WeakMap<Settings, Settings>();
  const noted = withReportFilter(rule, () => (descriptor) => notedDescriptor(descriptor, note));
  const gated: Rule.RuleModule = {
    ...rule,
    meta: { ...rule.meta, messages: { ...messages, ...notedMessages(messages, note) } },
    create(context) {
      const major = settingsMajor(context.settings);
      if (major === undefined || major >= from) {
        return rule.create(context);
      }
      const settings = raisedSettings(cache, context.settings, from);
      return noted.create(createContext(context, { settings: { value: settings } }));
    },
  };
  return withReplayDecoration(gated, upgradeDecoration(rule, from, note));
}
