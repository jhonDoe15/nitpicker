import { describe, expect, it } from 'vitest';
import { strictXml } from '../strict-xml.mts';
import { isSureOwnRule } from './own-rule.mts';

const XPATH = 'net.sourceforge.pmd.lang.rule.xpath.XPathRule';
const QUERY = '<property name="xpath"><value>//A</value></property>';
const EVERY_RULE = new Map([['violationSuppressXPath', 'any']]);

type Parts = { readonly attributes?: string; readonly inside?: string };

function isSure({
  attributes = `name="Own" language="java" class="${XPATH}"`,
  inside = `<properties>${QUERY}</properties>`,
}: Parts): boolean {
  const rule = strictXml(`<rule ${attributes}>${inside}</rule>`);
  return rule !== undefined && isSureOwnRule(rule, EVERY_RULE);
}

function withProperties(properties: string): Parts {
  return { inside: `<properties>${properties}</properties>` };
}

function definition(attributes: string, query = '//A[@B = $own]'): Parts {
  return withProperties(
    `<property ${attributes}/><property name="xpath"><value>${query}</value></property>`,
  );
}

describe('a rule the project writes as a query', () => {
  it.each<[string, Parts]>([
    ['with a query only', {}],
    [
      'with its texts',
      {
        attributes: `name="Own" language="java" class="${XPATH}" message="{0}" since="1" externalInfoUrl="u"`,
        inside: `<description/><priority>2</priority><example>{}</example><properties>${QUERY}</properties>`,
      },
    ],
    ['with a text of its own', definition('name="own" type="String" description="d" value="a"')],
    ['with a number of its own', definition('name="own" type="Integer" description="d" value="3"')],
    [
      'with a switch of its own',
      definition('name="own" type="Boolean" description="d" value="true"', '//A[$own]'),
    ],
    [
      'with a suppression',
      withProperties(`${QUERY}<property name="violationSuppressXPath" value=".//B"/>`),
    ],
  ])('surely loads %s', (_, parts) => {
    expect(isSure(parts)).toBe(true);
  });

  it.each<[string, Parts]>([
    ['without a name', { attributes: `language="java" class="${XPATH}"` }],
    ['without a language', { attributes: `name="Own" class="${XPATH}"` }],
    ['of another language', { attributes: `name="Own" language="xml" class="${XPATH}"` }],
    ['of a class of its own', { attributes: 'name="Own" language="java" class="demo.Own"' }],
    ['without a class', { attributes: 'name="Own" language="java"' }],
    [
      'for some Java versions',
      { attributes: `name="Own" language="java" class="${XPATH}" minimumLanguageVersion="17"` },
    ],
    ['with an unknown element', { inside: `<x/><properties>${QUERY}</properties>` }],
    [
      'with a wrong priority',
      { inside: `<priority>6</priority><properties>${QUERY}</properties>` },
    ],
    ['without properties', { inside: '' }],
    ['without a query', withProperties('')],
    ['with an empty query', withProperties('<property name="xpath"/>')],
    ['with two queries', withProperties(QUERY + QUERY)],
    ['with a wrong query', withProperties('<property name="xpath" value="//A["/>')],
    ['with an unknown variable', withProperties('<property name="xpath" value="//A[$own]"/>')],
    ['with an unknown property', withProperties(`${QUERY}<property name="version" value="1"/>`)],
    ['with an unnamed definition', definition('type="String" description="d" value="a"')],
    ['with an odd name', definition('name="a-b" type="String" description="d" value="a"')],
    [
      'with a definition of the query',
      withProperties('<property name="xpath" type="String" description="d" value="//A"/>'),
    ],
    [
      'with a definition every rule has',
      definition('name="violationSuppressXPath" type="String" description="d" value="a"', '//A'),
    ],
    [
      'with an unknown type',
      definition('name="own" type="Regex" description="d" value="a"', '//A'),
    ],
    ['with an undescribed definition', definition('name="own" type="String" value="a"', '//A')],
    [
      'with a blank description',
      definition('name="own" type="String" description=" " value="a"', '//A'),
    ],
    ['with no value', definition('name="own" type="String" description="d"', '//A')],
    [
      'with a value of another type',
      definition('name="own" type="Integer" description="d" value="a"', '//A'),
    ],
    [
      'with a limit',
      definition('name="own" type="Integer" description="d" value="1" min="0"', '//A'),
    ],
    [
      'with another element',
      withProperties(`${QUERY}<x name="own" type="String" description="d" value="a"/>`),
    ],
  ])('is left to PMD %s', (_, parts) => {
    expect(isSure(parts)).toBe(false);
  });
});
