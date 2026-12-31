import { describe, expect, it } from 'vitest';
import { strictXml } from './strict-xml.mts';

describe('reading XML that every parser accepts', () => {
  it('gives the elements with their attributes and their untrimmed text', () => {
    const root = strictXml(
      `<?xml version="1.0" encoding="UTF-8"?>\n<!-- a -->\n<a x="1 &lt; 2" y='"'>` +
        '<b> t &amp; u<!-- - --> v</b><c:d/><e><![CDATA[<&]]></e></a>\n',
    );

    expect(root?.name).toBe('a');
    expect([...(root?.attrs ?? [])]).toEqual([
      ['x', '1 < 2'],
      ['y', '"'],
    ]);
    expect(root?.children.map(({ name, text }) => [name, text])).toEqual([
      ['b', ' t & u v'],
      ['c:d', ''],
      ['e', '<&'],
    ]);
  });

  it.each([
    ['nothing', ''],
    ['two roots', '<a/><b/>'],
    ['text beside the root', '<a/>x'],
    ['character data beside the root', '<a/><![CDATA[ ]]>'],
    ['an open element', '<a><b></a>'],
    ['a wrong closing tag', '<a></b>'],
    ['a second closing tag', '<a></a></a>'],
    ['an attribute given twice', '<a x="1" x="2"/>'],
    ['an attribute without quotes', '<a x=1/>'],
    ['attributes that touch', '<a x="1"y="2"/>'],
    ['a less-than sign in an attribute', '<a x="<"/>'],
    ['a lone ampersand', '<a>a & b</a>'],
    ['an entity of its own', '<a>&own;</a>'],
    ['a character reference', '<a>&#1;</a>'],
    ['a control character', '<a>\u0001</a>'],
    ['the end of character data in text', '<a>]]></a>'],
    ['two dashes in a comment', '<a><!-- a -- b --></a>'],
    ['a comment that ends in three dashes', '<a><!-- a ---></a>'],
    ['a document type', '<!DOCTYPE a><a/>'],
    ['a processing instruction', '<a><?b c?></a>'],
    ['a declaration that is not first', ' <?xml version="1.0"?><a/>'],
    ['a byte order mark', '\uFEFF<a/>'],
    ['a space that is not one of XML after the root', '<a/>\u00A0'],
    ['a space that is not one of XML in a tag', '<a\u2028x="1"/>'],
    ['elements nested deeply', `${'<a>'.repeat(21)}${'</a>'.repeat(21)}`],
    [
      'many attributes',
      `<a${Array.from({ length: 51 }, (_, at) => ` a${String(at)}=""`).join('')}/>`,
    ],
    ['a long name', `<${'a'.repeat(101)}/>`],
    ['a long text', `<a>${'a'.repeat(100_000)}</a>`],
    ['another encoding', '<?xml version="1.0" encoding="UTF-16"?><a/>'],
  ])('is not sure about %s', (_, text) => {
    expect(strictXml(text)).toBeUndefined();
  });
});
