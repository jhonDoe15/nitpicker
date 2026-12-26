import { describe, expect, it } from 'vitest';
import { configFile, fixesFor } from './config-edits.mts';
import { operationFor } from './config-fixes.mts';
import { SPRING_CONFIG_RECIPES } from './config-recipes.mts';
import type {
  ConfigEntry,
  ProfiledDocument,
} from '../../../../adapters/spring/typed/config-types.mts';

const EXPOSURE = 'management.endpoints.web.exposure.include';
const UNSUPPORTED = 'left as is, its layout is not one --fix edits, change it by hand';

type Flagged = ConfigEntry | undefined;

function entry(key: string, value: string, line = 1, list = false): ConfigEntry {
  return { key, value, line, list };
}

function documentOf(name: string, entries: ConfigEntry[]): ProfiledDocument {
  return {
    path: name,
    main: true,
    fileProfile: undefined,
    profiles: [],
    negated: false,
    testOnly: false,
    testOrLocalOnly: false,
    entries,
  };
}

function planned(name: string, text: string, rule: string, entries: readonly Flagged[]) {
  const document = documentOf(
    name,
    entries.flatMap((found) => (found === undefined ? [] : [found])),
  );
  const items = entries.map((found) => {
    const target = { document, entry: found, rule, path: name, documents: [document] };
    return { target, op: operationFor(target) };
  });
  const { fixes, notes } = fixesFor(configFile({ path: name, text }), items);
  const edited = fixes
    .flatMap(({ edits }) => edits.flatMap((edit) => (edit.type === 'replace' ? [edit] : [])))
    .toSorted((left, right) => right.start - left.start)
    .reduce(
      (done, { start, end, text: added }) => done.slice(0, start) + added + done.slice(end),
      text,
    );
  return { edited, notes };
}

describe('the fixes of a configuration file that the entries no longer match', () => {
  it.each([
    ['ddl-auto', entry('spring.jpa.hibernate.ddl-auto', 'create')],
    ['actuator-exposure', entry(EXPOSURE, '*')],
    ['active-profile', entry('spring.profiles.active', 'dev')],
    ['risky-startup-flags', entry('spring.h2.console.enabled', 'true')],
  ])('leaves the line of %s alone and says so', (rule, stale) => {
    const text = 'another.key=1\n';

    expect(planned('application.properties', text, rule, [stale])).toEqual({
      edited: text,
      notes: [`application.properties:1 spring/${rule}: ${UNSUPPORTED}`],
    });
  });

  it('leaves a value the file writes differently from the parsed one', () => {
    const text = 'spring.jpa.hibernate.ddl-auto=upd\\u0061te\n';
    const stale = entry('spring.jpa.hibernate.ddl-auto', 'update');

    expect(planned('application.properties', text, 'ddl-auto', [stale]).edited).toBe(text);
  });

  it('leaves a profile whose key holds no word to rename', () => {
    const text = 'spring:\n  profiles.actif: dev\n';
    const profile = entry('spring.profiles.active', 'dev', 2);

    expect(planned('application.yml', text, 'active-profile', [profile]).edited).toBe(text);
  });

  it('has nothing to edit for an entry rule without an entry', () => {
    const document = documentOf('application.yml', []);
    const target = {
      document,
      entry: undefined,
      rule: 'ddl-auto',
      path: 'application.yml',
      documents: [document],
    };

    const result = fixesFor(configFile({ path: 'application.yml', text: '' }), [
      { target, op: { kind: 'remove' } },
    ]);

    expect(result).toEqual({
      fixes: [],
      notes: [`application.yml:1 spring/ddl-auto: ${UNSUPPORTED}`],
    });
  });
});

describe('renaming the profile of a list', () => {
  const profile = entry('spring.profiles.active', 'dev', 2, true);

  it('renames the key above the item', () => {
    const text = 'spring.profiles.active:\n  - dev\n';

    expect(planned('application.yml', text, 'active-profile', [profile]).edited).toBe(
      'spring.profiles.default:\n  - dev\n',
    );
  });

  it.each([
    ['no line above it names a key', 'x\n  - dev\n'],
    ['the item has no line above it', '# list\n- dev\n'],
  ])('leaves the list alone when %s', (_case, text) => {
    expect(planned('application.yml', text, 'active-profile', [profile])).toEqual({
      edited: text,
      notes: [`application.yml:2 spring/active-profile: ${UNSUPPORTED}`],
    });
  });
});

describe('adding the open-in-view setting', () => {
  it('has no place in a document without content', () => {
    expect(planned('application.yml', '\n', 'open-in-view', [undefined])).toEqual({
      edited: '\n',
      notes: [`application.yml:1 spring/open-in-view: ${UNSUPPORTED}`],
    });
  });
});

describe('narrowing an exposure list', () => {
  it.each([
    ['keeps what is safe in an unquoted flow list', '[*, info]', '[info]'],
    ['writes health unquoted when nothing safe is left', '[*]', '[health]'],
    ['writes health in the quotes of the list', "['*']", "['health']"],
  ])('%s', (_case, written, narrowed) => {
    const text = `include: ${written}\n`;
    const exposed = entry(EXPOSURE, '*', 1, true);

    expect(planned('application.yml', text, 'actuator-exposure', [exposed]).edited).toBe(
      `include: ${narrowed}\n`,
    );
  });

  it('removes the offending items of two separate lists of one file', () => {
    const text = 'include:\n  - info\n  - env\n  - health\n  - beans\n';
    const info = entry(EXPOSURE, 'info', 2, true);
    const env = entry(EXPOSURE, 'env', 3, true);
    const beans = entry(EXPOSURE, 'beans', 5, true);
    const document = documentOf('application.yml', [info, env, beans]);
    const items = [env, beans].map((found) => {
      const target = {
        document,
        entry: found,
        rule: 'actuator-exposure',
        path: document.path,
        documents: [document],
      };
      return { target, op: operationFor(target) };
    });

    const { fixes } = fixesFor(configFile({ path: document.path, text }), items);

    expect(fixes.map(({ edits }) => edits.length)).toEqual([1, 1]);
  });
});

describe('narrowing a flow list with an entry it cannot take apart', () => {
  it('leaves the list and says so', () => {
    const text = "include: ['${A:env}${B:}']\n";
    const exposed = entry(EXPOSURE, '${A:env}${B:}', 1, true);

    expect(planned('application.yml', text, 'actuator-exposure', [exposed])).toEqual({
      edited: text,
      notes: [`application.yml:1 spring/actuator-exposure: ${UNSUPPORTED}`],
    });
  });
});

describe('the operation for a flagged entry', () => {
  it.each([
    ['management.endpoints.access.default', 'unrestricted', 'read-only'],
    ['management.endpoint.env.access', 'unrestricted', 'none'],
  ])('lowers %s', (key, from, to) => {
    const operation = operationFor({ rule: 'actuator-exposure', entry: entry(key, from) });

    expect(operation.kind === 'value' ? operation.to(from) : operation.kind).toBe(to);
  });

  it.each([
    ['management.endpoint.env.enabled', 'true'],
    ['anything.else', 'x'],
  ])('removes %s', (key) => {
    expect(operationFor({ rule: 'actuator-exposure', entry: entry(key, 'true') })).toEqual({
      kind: 'remove',
    });
  });

  it.each([
    ['${A:${B:secret}}', '${A:${B}}'],
    ['${A:secret}', '${A}'],
  ])('drops the default of the placeholder %s', (value, expected) => {
    const operation = operationFor({
      rule: 'literal-secret',
      entry: entry('spring.datasource.password', value),
    });

    expect(operation.kind === 'value' ? operation.to(value) : operation.kind).toBe(expected);
  });

  it('replaces a placeholder that does not close as a whole', () => {
    const value = '${A:${B:update}';
    const operation = operationFor({
      rule: 'ddl-auto',
      entry: entry('spring.jpa.ddl-auto', value),
    });

    expect(operation.kind === 'value' ? operation.to(value) : operation.kind).toBe('validate');
  });

  it('cannot name a variable for a key that does not start with a letter', () => {
    expect(operationFor({ rule: 'literal-secret', entry: entry('1.password', 'x') })).toEqual({
      skip: '1_PASSWORD is not a usable environment variable name',
    });
  });

  it('switches schema generation off', () => {
    const generate = entry('spring.jpa.generate-ddl', 'true');
    const operation = operationFor({ rule: 'ddl-auto', entry: generate });

    expect(operation.kind === 'value' ? operation.to('true') : operation.kind).toBe('false');
  });

  it('leaves a profile of a group to be named by hand', () => {
    const group = entry('spring.profiles.include', 'dev');

    expect(operationFor({ rule: 'active-profile', entry: group })).toEqual({
      skip: 'name the profiles in a spring.profiles.group entry by hand',
    });
  });
});

describe('a configuration recipe', () => {
  const plan = SPRING_CONFIG_RECIPES[0]?.plan;

  it('plans nothing without a project to read', () => {
    expect(plan?.({ files: [], inputs: {} })).toEqual({ fixes: [], notes: [] });
  });
});
