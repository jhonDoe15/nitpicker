import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseXml } from '../../../../../shared/ingest/report-records.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { configKeys, modulesIn, moduleKey, sourceKey } from './config-modules.mts';
import { projectLayer, projectShare } from './project-share.mts';

const projectWith = useTempProjects('nitpicker-project-share-');
const METHOD_NAME = '<module name="MethodName"><property name="format" value="^[a-z]+$"/></module>';
const PARAGRAPH = '<module name="JavadocParagraph"/>';
const HOLDER = '<module name="SuppressWarningsHolder"/>';
const SETTING = '<property name="severity" value="warning"/>';

function config(modules: readonly string[], settings = SETTING): string {
  return `<module name="Checker">${settings}<module name="TreeWalker">${modules.join('')}</module></module>`;
}

const ANSWERED = config([METHOD_NAME, PARAGRAPH, '<module name="EmptyBlock"/>', HOLDER]);

function shared(modules: readonly string[], settings?: string, suppressions = '<suppressions/>') {
  const request = { answered: ANSWERED, suppressions, configFolder: '/work' };
  return projectShare({ ...request, config: config(modules, settings) });
}

function keysOf(text: string | undefined): string[] {
  return text === undefined ? [] : modulesIn(parseXml(text)).map(moduleKey);
}

function leftKeys(request: Parameters<typeof projectShare>[0]): string[] {
  return keysOf(projectShare(request)?.checkstyle);
}

function split(modules: readonly string[]): { engine: string[]; checkstyle: string[] } {
  const share = shared(modules);
  return { engine: keysOf(share?.engine), checkstyle: keysOf(share?.checkstyle) };
}

describe('projectShare', () => {
  it('starts no Checkstyle when the engine has every module with the same settings', () => {
    expect(split([METHOD_NAME, '<module name="EmptyBlock"/>'])).toEqual({
      engine: ['MethodName', 'EmptyBlock'],
      checkstyle: [],
    });
  });

  it('reads a module under its full name and with an error severity as the same module', () => {
    const name = 'com.puppycrawl.tools.checkstyle.checks.blocks.EmptyBlockCheck';
    const full = `<module name="${name}"><property name="severity" value="error"/></module>`;
    expect(split([full])).toEqual({ engine: ['EmptyBlock'], checkstyle: [] });
  });

  it('leaves Checkstyle modules the engine lacks or has with other settings', () => {
    const changed = METHOD_NAME.replace('[a-z]+', '[a-z_]+');
    expect(split([changed, '<module name="Mine"/>', '<module name="EmptyBlock"/>'])).toEqual({
      engine: ['EmptyBlock'],
      checkstyle: ['MethodName', 'Mine'],
    });
  });

  it('compares a changed message whatever the order of its attributes', () => {
    const module = (message: string): string =>
      `<module name="EmptyBlock"><message ${message}/></module>`;
    const answered = config([module('key="a" value="b"')]);
    const request = { answered, suppressions: '<suppressions/>', configFolder: '/work' };
    const left = (message: string): string[] =>
      leftKeys({ ...request, config: config([module(message)]) });
    expect(left('value="b" key="a"')).toEqual([]);
    expect(left('value="c" key="a"')).toEqual(['EmptyBlock']);
  });

  it('counts a module class of the project as one that may read Javadoc', () => {
    expect(split([PARAGRAPH, '<module name="org.demo.MyCheck"/>']).checkstyle).toEqual([
      'JavadocParagraph',
      'My',
    ]);
  });

  it('leaves both modules of one name to Checkstyle when one of them differs', () => {
    const changed = METHOD_NAME.replace('[a-z]+', '[a-z_]+');
    expect(split([METHOD_NAME, changed]).checkstyle).toEqual(['MethodName', 'MethodName']);
  });

  it('keeps the Javadoc modules together, as each reports Javadoc it cannot parse', () => {
    expect(split([PARAGRAPH, '<module name="JavadocMethod"/>', METHOD_NAME])).toEqual({
      engine: ['MethodName'],
      checkstyle: ['JavadocParagraph', 'JavadocMethod'],
    });
  });

  it.each(['WriteTag', 'JavadocMethod', 'MissingDeprecated', 'AtclauseOrder'])(
    'counts %s as a module that reads Javadoc or not',
    (name) => {
      const isReader = name !== 'WriteTag';
      expect(split([PARAGRAPH, `<module name="${name}"/>`]).engine).toEqual(
        isReader ? [] : ['JavadocParagraph'],
      );
    },
  );

  describe('with modules of the added checks', () => {
    const REGEXP = '<module name="Regexp"><property name="format" value="a"/></module>';
    const UNREAD = '<module name="Regexp"><property name="format" value="(?&lt;a&gt;a)"/></module>';
    const STYLE = '<module name="JavadocStyle"/>';

    it('gives the engine each one with its properties', () => {
      const share = shared([REGEXP, PARAGRAPH, STYLE]);
      expect(keysOf(share?.engine)).toEqual(['Regexp', 'JavadocParagraph', 'JavadocStyle']);
      expect(share?.added).toEqual([
        { name: 'Regexp', properties: { format: 'a' }, messages: {} },
        { name: 'JavadocStyle', properties: {}, messages: {} },
      ]);
    });

    it('keeps one that reads Javadoc only as text when a module that parses it is left', () => {
      expect(split([STYLE, PARAGRAPH, '<module name="JavadocMethod"/>'])).toEqual({
        engine: ['JavadocStyle'],
        checkstyle: ['JavadocParagraph', 'JavadocMethod'],
      });
    });

    it('leaves all of one name to Checkstyle when the engine cannot read one of them', () => {
      const share = shared([REGEXP, UNREAD, STYLE]);
      expect(keysOf(share?.checkstyle)).toEqual(['Regexp', 'Regexp']);
      expect(share?.added.map(({ name }) => name)).toEqual(['JavadocStyle']);
    });

    it('leaves one outside the TreeWalker to Checkstyle, which rejects it there', () => {
      const project = `<module name="Checker">${REGEXP}</module>`;
      const request = {
        answered: ANSWERED,
        suppressions: '<suppressions/>',
        configFolder: '/work',
      };
      expect(leftKeys({ ...request, config: project })).toEqual(['Regexp']);
    });
  });

  it.each([
    'org.demo.MethodName',
    'org.demo.MethodNameCheck',
    'com.puppycrawl.tools.checkstyle.checks.naming.MethodName',
  ])(
    'leaves %s to Checkstyle, which has no such module or runs the class of the project',
    (name) => {
      expect(split([METHOD_NAME.replace('"MethodName"', `"${name}"`)]).engine).toEqual([]);
    },
  );

  it('leaves a module in a place Checkstyle does not allow to Checkstyle, which rejects it', () => {
    const misplaced = METHOD_NAME.replace('MethodName', 'FileLength');
    const answered = `<module name="Checker">${misplaced}</module>`;
    const request = { answered, suppressions: '<suppressions/>', configFolder: '/work' };
    expect(leftKeys({ ...request, config: config([misplaced], '') })).toEqual(['FileLength']);
  });

  it('does not split a configuration with a suppression filter inside the TreeWalker', () => {
    const filter = '<property name="checks" value="MethodName"/>';
    expect(
      shared([`<module name="SuppressionSingleFilter">${filter}</module>`, METHOD_NAME]),
    ).toBeUndefined();
  });

  it('gives Checkstyle the filters with the modules it still runs', () => {
    expect(split([HOLDER, METHOD_NAME, '<module name="Mine"/>']).checkstyle).toEqual([
      'SuppressWarningsHolder',
      'Mine',
    ]);
  });

  it('does not split a configuration with a filter it cannot apply', () => {
    expect(shared(['<module name="SuppressionCommentFilter"/>', METHOD_NAME])).toBeUndefined();
  });

  it.each([
    ['<property name="tabWidth" value="4"/>', false],
    ['<property name="severity" value="ignore"/>', false],
    ['<property name="fileExtensions" value="xml"/>', false],
    ['<property name="fileExtensions" value="java, xml"/>', true],
  ])('reads the setting %s as harmless: %s', (setting, expected) => {
    expect(shared([METHOD_NAME], setting) !== undefined).toBe(expected);
  });
});

describe('projectLayer', () => {
  it('is known only with a folder and a readable suppression file', () => {
    const suppressions = path.join(projectWith({ 's.xml': '<suppressions/>' }), 's.xml');
    expect(projectLayer({ suppressions, configFolder: '/work' })).toEqual({
      suppressions: '<suppressions/>',
      configFolder: '/work',
    });
    expect(projectLayer({ suppressions, configFolder: '' })).toBeUndefined();
    expect(projectLayer({ suppressions: '', configFolder: '/work' })).toBeUndefined();
    expect(projectLayer({})).toBeUndefined();
  });
});

describe('sourceKey', () => {
  it('names a reported source as the configuration names its module', () => {
    const id = '<module name="MethodName"><property name="id" value="a.b"/></module>';
    const source = 'com.puppycrawl.tools.checkstyle.checks.naming.MethodNameCheck';
    expect(configKeys(config([id, METHOD_NAME]))).toEqual(
      new Set([sourceKey(`${source}#a.b`), sourceKey(source)]),
    );
  });
});
