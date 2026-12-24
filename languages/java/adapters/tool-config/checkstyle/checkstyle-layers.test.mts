import { describe, expect, it } from 'vitest';
import { layerCheckstyle } from './checkstyle-layers.mts';

const DOCTYPE_ID = '-//Checkstyle//DTD Checkstyle Configuration 1.3//EN';
const DOCTYPE_URL = 'https://checkstyle.org/dtds/configuration_1_3.dtd';
const DOCTYPE = `<!DOCTYPE module PUBLIC "${DOCTYPE_ID}" "${DOCTYPE_URL}">`;
const HEADER = `<?xml version="1.0" encoding="UTF-8"?>\n${DOCTYPE}\n`;

const NITPICKER = `<?xml version="1.0"?>
${DOCTYPE}
<module name="Checker">
  <property name="severity" value="\${org.checkstyle.google.severity}" default="warning"/>
  <module name="SuppressionFilter">
    <property name="file" value="\${org.checkstyle.google.suppressionfilter.config}"/>
  </module>
  <module name="LineLength">
    <property name="max" value="100"/>
    <property name="ignorePattern" value="^import.*"/>
  </module>
  <module name="TreeWalker">
    <module name="AvoidStarImport"/>
    <module name="RightCurly">
      <property name="id" value="RightCurlySame"/>
      <property name="option" value="same"/>
    </module>
    <module name="RightCurly">
      <property name="id" value="RightCurlyAlone"/>
      <property name="option" value="alone"/>
    </module>
    <module name="Indentation">
      <property name="basicOffset" value="2"/>
    </module>
  </module>
</module>
`;

const PROJECT = `<?xml version="1.0"?>
${DOCTYPE}
<module name="Checker">
  <property name="severity" value="error"/>
  <property name="charset" value="UTF-8"/>
  <module name="SuppressWarningsFilter"/>
  <module name="SuppressionFilter">
    <property name="file" value="\${config_loc}/suppressions.xml"/>
  </module>
  <module name="LineLength">
    <property name="max" value="140"/>
  </module>
  <module name="TreeWalker">
    <module name="SuppressWarningsHolder"/>
    <module name="com.puppycrawl.tools.checkstyle.checks.indentation.IndentationCheck">
      <property name="basicOffset" value="4"/>
    </module>
    <module name="MagicNumber"/>
    <module name="RightCurly">
      <property name="id" value="RightCurlyAlone"/>
      <property name="option" value="alone_or_singleline"/>
    </module>
  </module>
</module>
`;

describe('layering the project Checkstyle config over nitpicker', () => {
  it('takes the properties the project sets and keeps every other module and property', () => {
    expect(layerCheckstyle({ nitpickerText: NITPICKER, projectText: PROJECT, projectWins: true }))
      .toBe(`${HEADER}<module name="Checker">
  <property name="severity" value="error"/>
  <property name="charset" value="UTF-8"/>
  <module name="SuppressionFilter">
    <property name="file" value="\${org.checkstyle.google.suppressionfilter.config}"/>
  </module>
  <module name="LineLength">
    <property name="max" value="140"/>
    <property name="ignorePattern" value="^import.*"/>
  </module>
  <module name="TreeWalker">
    <module name="AvoidStarImport"/>
    <module name="RightCurly">
      <property name="id" value="RightCurlySame"/>
      <property name="option" value="same"/>
    </module>
    <module name="RightCurly">
      <property name="id" value="RightCurlyAlone"/>
      <property name="option" value="alone_or_singleline"/>
    </module>
    <module name="Indentation">
      <property name="basicOffset" value="4"/>
    </module>
    <module name="MagicNumber"/>
  </module>
  <module name="SuppressionFilter">
    <property name="file" value="\${config_loc}/suppressions.xml"/>
  </module>
</module>
`);
  });

  it('lets nitpicker keep the properties it sets when nitpicker is first', () => {
    const merged = layerCheckstyle({
      nitpickerText: NITPICKER,
      projectText: PROJECT,
      projectWins: false,
    });

    expect(
      merged.split('\n').filter((line) => /severity|"max"|basicOffset|option/.test(line)),
    ).toEqual([
      '  <property name="severity" value="${org.checkstyle.google.severity}" default="warning"/>',
      '    <property name="max" value="100"/>',
      '      <property name="option" value="same"/>',
      '      <property name="option" value="alone"/>',
      '      <property name="basicOffset" value="2"/>',
    ]);
  });

  it('matches by name when nitpicker has one module of that name, whatever the ids', () => {
    const projectText = `${HEADER}<module name="Checker">
  <module name="LineLength">
    <property name="id" value="LL"/>
    <property name="max" value="120"/>
  </module>
</module>`;

    expect(layerCheckstyle({ nitpickerText: NITPICKER, projectText, projectWins: true }))
      .toBe(`${HEADER}<module name="Checker">
  <property name="severity" value="\${org.checkstyle.google.severity}" default="warning"/>
  <module name="SuppressionFilter">
    <property name="file" value="\${org.checkstyle.google.suppressionfilter.config}"/>
  </module>
  <module name="LineLength">
    <property name="max" value="120"/>
    <property name="ignorePattern" value="^import.*"/>
    <property name="id" value="LL"/>
  </module>
  <module name="TreeWalker">
    <module name="AvoidStarImport"/>
    <module name="RightCurly">
      <property name="id" value="RightCurlySame"/>
      <property name="option" value="same"/>
    </module>
    <module name="RightCurly">
      <property name="id" value="RightCurlyAlone"/>
      <property name="option" value="alone"/>
    </module>
    <module name="Indentation">
      <property name="basicOffset" value="2"/>
    </module>
  </module>
</module>
`);
  });

  it('merges a module with no id into every nitpicker module of that name', () => {
    const projectText = `${HEADER}<module name="Checker">
  <module name="TreeWalker">
    <module name="RightCurly">
      <property name="option" value="alone_or_singleline"/>
    </module>
  </module>
</module>`;

    const merged = layerCheckstyle({ nitpickerText: NITPICKER, projectText, projectWins: true });

    expect(merged.split('\n').filter((line) => /RightCurly|id"|option/.test(line))).toEqual([
      '    <module name="RightCurly">',
      '      <property name="id" value="RightCurlySame"/>',
      '      <property name="option" value="alone_or_singleline"/>',
      '    <module name="RightCurly">',
      '      <property name="id" value="RightCurlyAlone"/>',
      '      <property name="option" value="alone_or_singleline"/>',
    ]);
  });

  it('uses the id to choose among several modules of that name, else appends', () => {
    const projectText = `${HEADER}<module name="Checker">
  <module name="TreeWalker">
    <module name="RightCurly">
      <property name="id" value="RightCurlyAlone"/>
      <property name="option" value="alone_or_singleline"/>
    </module>
    <module name="RightCurly">
      <property name="id" value="Other"/>
    </module>
  </module>
</module>`;

    const merged = layerCheckstyle({ nitpickerText: NITPICKER, projectText, projectWins: true });

    expect(merged.split('\n').filter((line) => /RightCurly|id"|option/.test(line))).toEqual([
      '    <module name="RightCurly">',
      '      <property name="id" value="RightCurlySame"/>',
      '      <property name="option" value="same"/>',
      '    <module name="RightCurly">',
      '      <property name="id" value="RightCurlyAlone"/>',
      '      <property name="option" value="alone_or_singleline"/>',
      '    <module name="RightCurly">',
      '      <property name="id" value="Other"/>',
    ]);
  });

  it('refuses a config that does not start at the Checker', () => {
    expect(() =>
      layerCheckstyle({
        nitpickerText: NITPICKER,
        projectText: '<module name="TreeWalker"/>',
        projectWins: true,
      }),
    ).toThrow('The Checkstyle config must have a Checker module at its root, not TreeWalker');
  });

  it('refuses a config whose root module has no name', () => {
    expect(() =>
      layerCheckstyle({ nitpickerText: NITPICKER, projectText: '<module/>', projectWins: true }),
    ).toThrow(/^The Checkstyle config must have a Checker module at its root, not $/u);
  });
});
