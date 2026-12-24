import { describe, expect, it } from 'vitest';
import { scanKotlinSource } from '../kotlin-source.mts';
import { sqlStringBuilding } from '../security/sql.mts';
import { kotlinDeclarations } from '../security/sql-values.mts';

const CONST = 'const val sorting = "id" + "name"';
const COMPUTED = 'var sorting = read()';

function reports(declarations: string, expression: string, parameter = 'db: Db'): boolean {
  const source = `${declarations}\nfun f(${parameter}) = db.query("SELECT * FROM t ORDER BY \${${expression}}")\n`;
  const scanned = scanKotlinSource(source);
  return sqlStringBuilding(scanned, { declarations: kotlinDeclarations([scanned]) }).length > 0;
}

describe('a qualified lower-case constant in SQL', () => {
  it.each([
    ['an object', `object Q { ${CONST} }`, 'Q.sorting'],
    ['an object with a base class', `object Q : Base<Row>(Rows("x")) { ${CONST} }`, 'Q.sorting'],
    ['a nested object', `object Outer { object Q { ${CONST} } }`, 'Outer.Q.sorting'],
    ['a companion', `class Q(val db: Db) { companion object { ${CONST} } }`, 'Q.sorting'],
    ['a named companion', `class Q { companion object Keys : Base() { ${CONST} } }`, 'Q.sorting'],
  ])('is fixed text when %s declares it', (_owner, declarations, expression) => {
    expect(reports(declarations, expression)).toBe(false);
  });

  it.each([
    ['a value, not a type', `object Q { ${CONST} }`, 'request.sorting'],
    ['a type of another file', `object Q { ${CONST} }`, 'Other.sorting'],
    ['a type of another package', `object Q { ${CONST} }`, 'com.other.Q.sorting'],
    ['an imported type', `import com.other.Q\nclass Ui { object Q { ${CONST} } }`, 'Q.sorting'],
    ['an import alias', `import com.other.R as Q\nclass Ui { object Q { ${CONST} } }`, 'Q.sorting'],
    ['a type that computes it', `object Q { ${COMPUTED} }`, 'Q.sorting'],
    [
      'a type that inherits another member',
      `object A { object Q { ${CONST} } }\nopen class Base { ${COMPUTED} }\nobject B { object Q : Base() }`,
      'B.Q.sorting',
    ],
    [
      'one of two types of that name',
      `object A { object Q { ${CONST} } }\nobject B { object Q : Imported() }`,
      'B.Q.sorting',
    ],
    ['a type whose nested object declares it', `object Q { object In { ${CONST} } }`, 'Q.sorting'],
    ['a type without a body', `${CONST}\nobject Q`, 'Q.sorting'],
    ['a companion by its name', `class Q { companion object { ${CONST} } }`, 'Q.Companion.sorting'],
  ])('is reported on %s', (_owner, declarations, expression) => {
    expect(reports(declarations, expression)).toBe(true);
  });

  it('is reported on a parameter named like the type', () => {
    expect(reports(`object Q { ${CONST} }`, 'Q.sorting', 'db: Db, Q: Request')).toBe(true);
  });
});
