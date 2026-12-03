package fixtures.checkstyle;/** * Lone return after the opening. */public class LineBreaks {  /**      * Spaces then a lone return.   */  int a;  /** Text on the opening line.   */  int b;  /**   */  int c;  /**
   * Return and line feed after the opening.
   */
  int d;

  /*     todo: lower   */  int e;  /*   **********   x   */  int f;
  /*     todo: mid
     x
   */
  int g;

  // todo: line  int h;}