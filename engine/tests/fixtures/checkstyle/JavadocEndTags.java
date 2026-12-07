package fixtures.checkstyle;

/** Fixture class. */
public class JavadocEndTags {
  /**
   * Space after the slash </ b> here.
   */
  int a1;

  /**
   * Digit after the slash </3 here.
   */
  int a2;

  /**
   * Empty end tag </> here.
   */
  int a3;

  /**
   * Slash at the line end </
   */
  int a4;

  /** Opening line </ b> here. */
  int a5;

  /** Opening line </3 here. */
  int a6;

  /**
   * Inside <b>bold </ b> text</b>.
   */
  int a7;

  /**
   * Inside <b>x </> y</b>.
   */
  int a8;

  /**
   * Unclosed <b>x </> y.
   */
  int a9;

  /**
   * Nested <b><p>x </> y</b> z.
   */
  int a10;

  /**
   * Inline <b>{@link Object </>}</b> z.
   */
  int a11;

  /**
   * Inline {@link Object <b>x </></b>} z.
   */
  int a12;

  /**
   * Underscore </_b> here.
   */
  int a13;

  /**
   * Accent </é> here.
   */
  int a14;

  /**
   * Emoji 😀 </ b> here.
   */
  int a15;

  /** Tail </*/
  int a16;

  /**
   * First </ b> and then </p> again.
   */
  int a17;

  /**
   * Summary.
   *
   * @param x value </ b> here
   */
  void a18(int x) {}

  /**
   * Comment <!-- </ b> --> is fine.
   */
  int a19;

  /**
   * Code {@code </ b>} is fine.
   */
  int a20;
}
