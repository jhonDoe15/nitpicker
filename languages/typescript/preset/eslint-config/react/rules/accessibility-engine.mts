import { isDeepStrictEqual } from 'node:util';
import { fieldOf, fieldsOf } from '../../../../../../shared/values/readers.mts';

const SETTINGS_KEY = 'jsx-a11y-x';
const RULE_PREFIX = 'jsx-a11y/';
const NO_OPTIONS: readonly unknown[] = [];
const LIST_ROLES = ['listbox', 'menu', 'menubar', 'radiogroup', 'tablist', 'tree', 'treegrid'];

const PRESET_OPTIONS: Readonly<Record<string, readonly unknown[]>> = {
  'control-has-associated-label': [
    {
      ignoreElements: ['audio', 'canvas', 'embed', 'input', 'select', 'td', 'textarea', 'tr', 'video'],
      ignoreRoles: [
        'grid',
        'listbox',
        'menu',
        'menubar',
        'radiogroup',
        'row',
        'tablist',
        'toolbar',
        'tree',
        'treegrid',
      ],
      includeRoles: ['alert', 'dialog'],
    },
  ],
  'interactive-supports-focus': [
    { tabbable: ['button', 'checkbox', 'link', 'searchbox', 'spinbutton', 'switch', 'textbox'] },
  ],
  'label-has-associated-control': [{ controlComponents: ['[A-Z]*'] }],
  'mouse-events-have-key-events': [
    {
      hoverInHandlers: ['onMouseOver', 'onMouseEnter'],
      hoverOutHandlers: ['onMouseOut', 'onMouseLeave'],
    },
  ],
  'no-interactive-element-to-noninteractive-role': [
    { tr: ['none', 'presentation'], canvas: ['img'] },
  ],
  'no-noninteractive-element-interactions': [
    {
      handlers: [
        'onClick',
        'onError',
        'onLoad',
        'onMouseDown',
        'onMouseUp',
        'onKeyPress',
        'onKeyDown',
        'onKeyUp',
      ],
      alert: ['onKeyUp', 'onKeyDown', 'onKeyPress'],
      body: ['onError', 'onLoad'],
      dialog: ['onKeyUp', 'onKeyDown', 'onKeyPress'],
      iframe: ['onError', 'onLoad'],
      img: ['onError', 'onLoad'],
    },
  ],
  'no-noninteractive-element-to-interactive-role': [
    {
      ul: LIST_ROLES,
      ol: LIST_ROLES,
      li: ['menuitem', 'menuitemradio', 'menuitemcheckbox', 'option', 'row', 'tab', 'treeitem'],
      table: ['grid'],
      td: ['gridcell'],
      fieldset: ['radiogroup', 'presentation'],
    },
  ],
  'no-noninteractive-tabindex': [{ tags: [], roles: ['tabpanel'], allowExpressionValues: true }],
  'no-static-element-interactions': [
    {
      allowExpressionValues: true,
      handlers: ['onClick', 'onMouseDown', 'onMouseUp', 'onKeyPress', 'onKeyDown', 'onKeyUp'],
    },
  ],
};

/** The plugin's `defaultOptions` that the preset leaves as they are: ESLint merges them into the options it gives. */
const PLUGIN_DEFAULTS: Readonly<Record<string, Readonly<Record<string, unknown>>>> = {
  'alt-text': { elements: ['img', 'object', 'area', 'input[type="image"]'] },
  'anchor-ambiguous-text': { words: ['click here', 'here', 'link', 'a link', 'learn more'] },
  'anchor-has-content': { components: [] },
  'anchor-is-valid': {
    components: [],
    specialLink: [],
    aspects: ['noHref', 'invalidHref', 'preferButton'],
  },
  'aria-role': { allowedInvalidRoles: [], ignoreNonDOM: false },
  'autocomplete-valid': { inputComponents: [] },
  'control-has-associated-label': { labelAttributes: [], controlComponents: [] },
  'heading-has-content': { components: [] },
  'img-redundant-alt': { components: [], words: [] },
  'interactive-supports-focus': {},
  'label-has-associated-control': {
    labelComponents: [],
    labelAttributes: [],
    assert: 'either',
    depth: 2,
  },
  'media-has-caption': { audio: [], video: [], track: [] },
  'mouse-events-have-key-events': {},
  'no-autofocus': { ignoreNonDOM: false },
  'no-distracting-elements': { elements: ['marquee', 'blink'] },
  'no-interactive-element-to-noninteractive-role': {},
  'no-noninteractive-element-interactions': {},
  'no-noninteractive-element-to-interactive-role': {},
  'no-noninteractive-tabindex': {},
  'no-redundant-roles': {},
  'no-static-element-interactions': {},
};

const PLAIN_RULES = [
  'aria-activedescendant-has-tabindex',
  'aria-props',
  'aria-proptypes',
  'aria-unsupported-elements',
  'click-events-have-key-events',
  'html-has-lang',
  'iframe-has-title',
  'no-access-key',
  'no-aria-hidden-on-focusable',
  'prefer-tag-over-role',
  'role-has-required-aria-props',
  'role-supports-aria-props',
  'scope',
  'tabindex-no-positive',
];

/** The options as ESLint hands them to the rule: the preset's first object over the plugin's defaults. */
function effective(name: string, options: readonly unknown[]): readonly unknown[] {
  const defaults = PLUGIN_DEFAULTS[name];
  const [first = {}, ...rest] = options;
  const object = typeof first === 'object' && first !== null && !Array.isArray(first);
  return defaults === undefined || rest.length > 0 || !object
    ? options
    : [{ ...defaults, ...fieldsOf(first) }];
}

/** The jsx-a11y rules the engine runs, each with the only options it runs them with: the preset's, as ESLint
 * gives them to the rule. */
export const ENGINE_JSX_A11Y_RULES: ReadonlyMap<string, readonly unknown[]> = new Map(
  [...PLAIN_RULES, ...Object.keys(PLUGIN_DEFAULTS)]
    .sort()
    .map((name) => [`${RULE_PREFIX}${name}`, effective(name, PRESET_OPTIONS[name] ?? NO_OPTIONS)]),
);

function optionsOf(setting: unknown): readonly unknown[] {
  return Array.isArray(setting) ? setting.slice(1) : NO_OPTIONS;
}

/** A rule the engine runs for a group: one of its ports, with the preset's options and no `jsx-a11y-x` settings. */
export function isJsxA11yRuleOnEngine(
  [ruleId, setting]: readonly [string, unknown],
  settings: unknown,
): boolean {
  const options = ENGINE_JSX_A11Y_RULES.get(ruleId);
  const name = ruleId.slice(RULE_PREFIX.length);
  return (
    options !== undefined &&
    fieldOf(settings, SETTINGS_KEY) === undefined &&
    isDeepStrictEqual(effective(name, optionsOf(setting)), options)
  );
}
