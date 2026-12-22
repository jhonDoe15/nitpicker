import { describe, expect, it } from 'vitest';
import { isBoilerplate } from './boilerplate.mts';

describe('clones of declarations only', () => {
  it.each([
    [
      'typescript',
      'a class of accessors and fields',
      [
        'export class Point {',
        '  private readonly x: number;',
        '  @Input() label: string;',
        '  constructor(x: number) {',
        '    this.x = x;',
        '  }',
        '  get value(): number {',
        '    return this.x;',
        '  }',
        '}',
      ],
    ],
    [
      'python',
      'a dataclass with fields and an init',
      [
        '@dataclass',
        'class Record:',
        '    name: str = "a"',
        '    count: int',
        '    def __init__(self, name):',
        '        self.name = name',
        '        super().__init__()',
      ],
    ],
    [
      'kotlin',
      'a data class with enum constants',
      [
        'data class Person(',
        '    val name: String = "",',
        '    private val age: Int? = null,',
        ')',
        'FIRST("a", 1),',
        'SECOND("b", 2);',
      ],
    ],
    [
      'python',
      'an enum class of members',
      ['class Kind(Enum):', '    FIRST = "first"', '    SECOND = auto()', '    THIRD = 3'],
    ],
    [
      'kotlin',
      'a data class whose typed defaults call functions',
      [
        'data class View(',
        '    val tags: List<String> = emptyList(),',
        '    val at: Instant = Instant.now(),',
        '    val counts: MutableMap<String, Int> = mutableMapOf(),',
        ')',
      ],
    ],
    [
      'java',
      'a bean of fields, a constructor and accessors',
      [
        'public class Point {',
        '    private final int x;',
        '    private String label = "";',
        '    public Point(int x) {',
        '        this.x = x;',
        '    }',
        '    @Override',
        '    public int getX() {',
        '        return x;',
        '    }',
        '}',
      ],
    ],
    [
      'go',
      'a struct, its constructor and error checks',
      [
        'type Point struct {',
        '\tX     int    `json:"x"`',
        '\tLabel string',
        '}',
        'func NewPoint(x int) (*Point, error) {',
        '\tif err != nil {',
        '\t\treturn nil, err',
        '\t}',
        '\treturn &Point{',
        '\t\tX: x,',
        '\t}, nil',
        '}',
        'func (p *Point) Name() string {',
        '\treturn p.Label',
        '}',
      ],
    ],
  ])('treats %s %s as boilerplate', (syntax, _, lines) => {
    expect(isBoilerplate(lines, syntax)).toBe(true);
  });

  it.each([
    ['typescript', ['const total = items.reduce((sum, item) => sum + item, 0);']],
    ['typescript', ['  get value(): number {', '    return this.x + 1;', '  }']],
    ['python', ['class Record:', '    def total(self):', '        return sum(self.items)']],
    ['kotlin', ['data class Person(', '    val name: String = "",', ')', 'println(name)']],
    ['kotlin', ['fun total() {', '    val sum = compute(items)', '    return sum', '}']],
    ['python', ['TOTAL = compute(items)', 'print(TOTAL)']],
    ['java', ['public int total() {', '    int sum = compute(items);', '    return sum;', '}']],
    ['go', ['func total(items []int) int {', '\tsum := compute(items)', '\treturn sum', '}']],
  ])('treats %s code with logic as code', (syntax, lines) => {
    expect(isBoilerplate(lines, syntax)).toBe(false);
  });

  it('treats nothing at all as code', () => {
    expect(isBoilerplate(['', '  '], 'python')).toBe(false);
  });
});

describe('a syntax without patterns', () => {
  it.each(['cobol', ''])('is refused for %j', (syntax) => {
    expect(() => isBoilerplate(['x'], syntax)).toThrow(new TypeError(`Unknown syntax ${syntax}`));
  });
});
