package fixtures.checkstyle;

/** Fixture class. */
public class JavadocInlineNames {
  /**
   * Digit {@1x} here.
   */
  int k1;

  /**
   * Dash {@my-tag x} here.
   */
  int k2;

  /**
   * Dot {@a.b x} here.
   */
  int k3;

  /**
   * Underscore {@a_b} here.
   */
  int k4;

  /**
   * Bang {@a!b c} here.
   */
  int k5;

  /**
   * Leading dash {@-x} here.
   */
  int k6;

  /**
   * Hash {@a#b} here.
   */
  int k7;

  /**
   * Brace {@a{b} c} here.
   */
  int k8;

  /**
   * Colon {@a:b x} here.
   */
  int k9;

  /**
   * Leading dot {@.a x} here.
   */
  int k10;

  /**
   * Leading colon {@:a x} here.
   */
  int k11;

  /**
   * Paren {@a(b) x} here.
   */
  int k12;

  /**
   * Custom {@custom a{b} c} here.
   */
  int k13;

  /**
   * Custom {@custom a{b}.
   */
  int k14;

  /**
   * Code {@code!x} here.
   */
  int k15;

  /**
   * Linkplain {@linkplain#x} here.
   */
  int k16;
}
