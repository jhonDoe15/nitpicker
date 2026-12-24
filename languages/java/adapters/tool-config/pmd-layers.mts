import {
  childrenNamed,
  parseXml,
  type XmlElement,
} from '../../../../shared/ingest/report-records.mts';
import type {
  PmdLayerInput,
  PmdLayers,
  ProjectLayer,
  ProjectSplit,
  RuleCatalog,
} from './pmd-types.mts';
import { element, renderXml } from '../../../../shared/xml/xml-write.mts';
import {
  excludedNames,
  referenceOf,
  scopedRulesOf,
  withHelpers,
} from './pmd/pmd-rule-elements.mts';

const PROPERTIES = 'properties';
const DESCRIPTION = 'description';
const EXCLUDE = 'exclude';

const DECLARATION = '<?xml version="1.0" encoding="UTF-8"?>\n';
const CHILD_ORDER = [DESCRIPTION, 'priority', PROPERTIES, EXCLUDE, 'example'];
const ASSERT_RULE = 'UnitTestShouldIncludeAssert';

function catalogOf({
  ruleset,
  helpers,
  testRuleset,
  mainRuleset,
}: {
  ruleset: XmlElement;
  helpers: readonly string[];
  testRuleset: XmlElement;
  mainRuleset: XmlElement;
}): RuleCatalog {
  const definitions: RuleCatalog['definitions'] = new Map();
  const covers: RuleCatalog['covers'] = new Map();
  const mainCovers: RuleCatalog['mainCovers'] = new Map();
  for (const { file, rule, element: definition } of scopedRulesOf(testRuleset)) {
    definitions.set(String(rule), { file, element: definition, testOnly: true });
  }
  for (const { file, rule, element: definition } of scopedRulesOf(mainRuleset)) {
    if (rule === undefined) {
      mainCovers.set(file, excludedNames(definition));
    } else {
      definitions.set(rule, { file, element: definition, mainOnly: true });
    }
  }
  for (const rule of childrenNamed(ruleset, 'rule')) {
    const { file, rule: name } = referenceOf(rule);
    if (name === undefined) {
      covers.set(file, excludedNames(rule));
    } else {
      definitions.set(name, {
        file,
        element: name === ASSERT_RULE && helpers.length > 0 ? withHelpers(rule, helpers) : rule,
      });
    }
  }
  return { definitions, covers, mainCovers };
}

function covered(covers: RuleCatalog['covers'], file: string, name: string): boolean {
  return covers.has(file) && covers.get(file)?.has(name) !== true;
}

function runsRule({ definitions, covers }: RuleCatalog, file: string, name: string): boolean {
  return definitions.has(name) || covered(covers, file, name);
}

function mergedProperties(base: readonly XmlElement[], over: readonly XmlElement[]): XmlElement[] {
  const names = new Set(over.map(({ attrs }) => attrs['name']));
  return [...base.filter(({ attrs }) => !names.has(attrs['name'])), ...over];
}

function mergedChildren(base: XmlElement, over: XmlElement, name: string): XmlElement[] {
  const left = childrenNamed(base, name);
  const right = childrenNamed(over, name);
  if (name === PROPERTIES) {
    const properties = mergedProperties(
      left.flatMap((group) => group.children),
      right.flatMap((group) => group.children),
    );
    return properties.length === 0 ? [] : [element(PROPERTIES, {}, properties)];
  }
  if (name === EXCLUDE) {
    const names = new Set(right.map(({ attrs }) => attrs['name']));
    return [...left.filter(({ attrs }) => !names.has(attrs['name'])), ...right];
  }
  return right.length > 0 ? right : left;
}

function overlay(base: XmlElement, over: XmlElement): XmlElement {
  if ((base.attrs['ref'] === undefined) !== (over.attrs['ref'] === undefined)) {
    return over;
  }
  const present = new Set([...base.children, ...over.children].map(({ name }) => name));
  const names = [
    ...CHILD_ORDER.filter((name) => present.has(name)),
    ...[...present].filter((name) => !CHILD_ORDER.includes(name)),
  ];
  return {
    ...base,
    attrs: { ...base.attrs, ...over.attrs },
    children: names.flatMap((name) => mergedChildren(base, over, name)),
  };
}

function wholeCategory({
  rule,
  file,
  catalog,
}: {
  rule: XmlElement;
  file: string;
  catalog: RuleCatalog;
}): XmlElement | XmlElement[] {
  const covered = catalog.covers.get(file) ?? catalog.mainCovers.get(file);
  if (covered === undefined) {
    const named = [...catalog.definitions].filter(([, entry]) => entry.file === file);
    const present = excludedNames(rule);
    const added = named.map(([name]) => name).filter((name) => !present.has(name));
    return added.length === 0
      ? rule
      : {
          ...rule,
          children: [...rule.children, ...added.map((name) => element(EXCLUDE, { name }))],
        };
  }
  const own = excludedNames(rule);
  return [...covered]
    .filter((name) => !(catalog.definitions.has(name) || own.has(name)))
    .map((name) => element('rule', { ref: `${file}/${name}` }));
}

function splitProjectRule(
  rule: XmlElement,
  catalog: RuleCatalog,
  projectWins: boolean,
): ProjectSplit {
  const { file, rule: name } = referenceOf(rule);
  if (name === undefined) {
    return { kept: [wholeCategory({ rule, file, catalog })].flat(), replaced: [] };
  }
  const definition = catalog.definitions.get(name);
  if (definition === undefined) {
    return covered(catalog.mainCovers, file, name)
      ? { kept: [], replaced: [], main: [[name, rule]] }
      : { kept: [rule], replaced: runsRule(catalog, file, name) ? [name] : [] };
  }
  const merged = projectWins
    ? overlay(definition.element, rule)
    : overlay(rule, definition.element);
  if (definition.testOnly) {
    return { kept: [], replaced: [], tests: [[name, merged]] };
  }
  return definition.mainOnly
    ? { kept: [], replaced: [], main: [[name, merged]] }
    : { kept: [merged], replaced: [name] };
}

function projectLayer(
  projectRuleset: string,
  catalog: RuleCatalog,
  projectWins: boolean,
): ProjectLayer {
  const project = parseXml(projectRuleset);
  const layers = project.children.map((child): ProjectSplit =>
    child.name === 'rule'
      ? splitProjectRule(child, catalog, projectWins)
      : { kept: [child], replaced: [] },
  );
  return {
    tests: new Map(layers.flatMap(({ tests = [] }) => tests)),
    main: new Map(layers.flatMap(({ main = [] }) => main)),
    replaced: [...new Set(layers.flatMap(({ replaced }) => replaced))],
    ruleset: { ...project, children: layers.flatMap(({ kept }) => kept) },
  };
}

function wrapperRuleset({
  name,
  text,
  path,
  excluded,
  rules,
}: {
  name: string;
  text: string;
  path: string;
  excluded: readonly string[];
  rules: readonly XmlElement[];
}): string {
  const description = element(DESCRIPTION);
  description.text = text;
  const wrapper = element('ruleset', { name, xmlns: 'http://pmd.sourceforge.net/ruleset/2.0.0' }, [
    description,
    element(
      'rule',
      { ref: path },
      excluded.map((rule) => element(EXCLUDE, { name: rule })),
    ),
    ...rules,
  ]);
  return `${DECLARATION}${renderXml(wrapper)}\n`;
}

function nitpickerRuleset({
  nitpickerPath,
  catalog,
  replaced,
  helpers,
}: {
  nitpickerPath: string;
  catalog: RuleCatalog;
  replaced: readonly string[];
  helpers: readonly string[];
}): string {
  const assertion =
    helpers.length > 0 && !replaced.includes(ASSERT_RULE)
      ? catalog.definitions.get(ASSERT_RULE)?.element
      : undefined;
  return wrapperRuleset({
    name: 'nitpicker',
    text: "Nitpicker's PMD rules, without the rules the project's ruleset sets itself.",
    path: nitpickerPath,
    excluded: [...replaced, ...(assertion === undefined ? [] : [ASSERT_RULE])],
    rules: assertion === undefined ? [] : [assertion],
  });
}

function mainRuleset(mainPath: string, overlaid: ReadonlyMap<string, XmlElement>): string {
  return wrapperRuleset({
    name: 'nitpicker-main-rules',
    text: "Nitpicker's main-only PMD rules, with the project's settings over them.",
    path: mainPath,
    excluded: [...overlaid.keys()],
    rules: [...overlaid.values()],
  });
}

function testRuleset(catalog: RuleCatalog, overlaid: ReadonlyMap<string, XmlElement>): string {
  const description = element(DESCRIPTION);
  description.text = "Nitpicker's test-only PMD rules, with the project's settings over them.";
  const rules = [...catalog.definitions]
    .filter(([, entry]) => entry.testOnly)
    .map(([name, entry]) => overlaid.get(name) ?? entry.element);
  const wrapper = element(
    'ruleset',
    { name: 'nitpicker-test-rules', xmlns: 'http://pmd.sourceforge.net/ruleset/2.0.0' },
    [description, ...rules],
  );
  return `${DECLARATION}${renderXml(wrapper)}\n`;
}

export function layerPmdRulesets({
  nitpickerPath,
  nitpickerText,
  testText,
  mainPath,
  mainText,
  projectText,
  projectWins,
  assertionHelpers = [],
}: PmdLayerInput): PmdLayers {
  const catalog = catalogOf({
    ruleset: parseXml(nitpickerText),
    helpers: assertionHelpers,
    testRuleset: parseXml(testText),
    mainRuleset: parseXml(mainText),
  });
  const project =
    projectText === undefined ? undefined : projectLayer(projectText, catalog, projectWins);
  const replaced = project?.replaced ?? [];
  const nitpicker = nitpickerRuleset({
    nitpickerPath,
    catalog,
    replaced,
    helpers: assertionHelpers,
  });
  if (project === undefined) {
    return {
      nitpicker,
      replaced,
      overlaid: [],
      project: undefined,
      tests: undefined,
      main: undefined,
    };
  }
  return {
    nitpicker,
    replaced,
    overlaid: [...project.tests.keys(), ...project.main.keys()],
    tests: testRuleset(catalog, project.tests),
    main: mainRuleset(mainPath, project.main),
    project: `${DECLARATION}${renderXml(project.ruleset)}\n`,
  };
}
