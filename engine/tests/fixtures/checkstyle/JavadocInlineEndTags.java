package fixtures.checkstyle;

/** Fixture class. */
public class JavadocInlineEndTags {
  /**
   * Link {@link Object </p>} here.
   */
  int b1;

  /**
   * Link {@link Object text </p>} here.
   */
  int b2;

  /**
   * Custom {@custom text </p>} here.
   */
  int b3;

  /**
   * Linkplain {@linkplain Object </b>} here.
   */
  int b4;

  /** Opening {@link Object </p>} here. */
  int b5;

  /**
   * Nested {@link Object <b>x</i>} here.
   */
  int b6;

  /**
   * In para <p>text {@link Object </p>} here.
   */
  int b7;

  /**
   * Summary.
   *
   * @param x see {@link Object </p>} here
   */
  void b8(int x) {}

  /**
   * Link {@link Object
   * </p>} here.
   */
  int b9;

  /**
   * Bold <b>x {@link Object </b>} y</b> z.
   */
  int b10;

  /**
   * Code {@code x </p>} is fine.
   */
  int b11;

  /**
   * Literal {@literal x </p>} is fine.
   */
  int b12;

  /**
   * Nested {@link Object <b>x</b>} is fine.
   */
  int b13;

  /**
   * Value {@value Object#X text} here.
   */
  int b14;

  /**
   * Value {@value Object#X <b>y</b>} here.
   */
  int b15;

  /**
   * Value {@value Object#X </p>} here.
   */
  int b16;

  /**
   * Value {@value Object#X </ p>} here.
   */
  int b17;

  /**
   * Value {@value #X
   * </p>} here.
   */
  int b18;

  /**
   * Value {@value Object#X foo bar} here.
   */
  int b19;

  /**
   * Value {@value Object#X 3} here.
   */
  int b20;

  /**
   * Value {@value Object#X foo.bar} here.
   */
  int b21;

  /**
   * Value {@value Object#X </3>} here.
   */
  int b22;

  /**
   * Value {@value Object#X
   * text} here.
   */
  int b23;

  /**
   * Value {@value Object#X} is fine.
   */
  int b24;
}
