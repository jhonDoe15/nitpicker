import { describe, expect, it } from 'vitest';
import { readCpdXml } from './cpd-xml.mts';

const HEAD = '<?xml version="1.0"?><pmd-cpd xmlns="https://pmd-code.org/schema/cpd-report">';

describe('readCpdXml', () => {
  it('reads the files of each duplication by path, past code fragments and comments', () => {
    const xml = `${HEAD}
      <file path="Listed.java" totalNumberOfTokens="9"/>
      <duplication lines="3" tokens="120">
        <file line="5" endline="7" column="2" endcolumn="9" path="b/R&amp;D>.java"/>
        <file line="1" endline="3" path='a/A.java'></file>
        <codefragment><![CDATA[String xml = "</duplication><file path='x'/>";]]></codefragment>
      </duplication>
      <!-- <duplication lines="1" tokens="1"><file path="c.java"/></duplication> -->
      <error filename="Broken.java" msg="Lexical error at &lt;EOF&gt;"></error>
    </pmd-cpd>\n`;

    expect(readCpdXml(xml, String)).toEqual({
      duplications: [
        {
          lines: 3,
          tokens: 120,
          ranges: [
            { file: 'a/A.java', line: 1, endLine: 3 },
            { file: 'b/R&D>.java', line: 5, endLine: 7, column: 2, endColumn: 9 },
          ],
        },
      ],
      errors: ['Broken.java: Lexical error at <EOF>'],
    });
  });

  it('reads a report without duplications and rejects one cut short', () => {
    const empty = { duplications: [], errors: [] };

    expect(readCpdXml('<pmd-cpd version="1.0.0"/>', String)).toEqual(empty);
    expect(() => readCpdXml(`${HEAD}<duplication lines="3" tokens="1">`, String)).toThrow(
      'is not closed',
    );
  });
});
