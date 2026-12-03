package fixtures.checkstyle;

/**
 * Class summary.
 * </p>
 */
public class JavadocErrors {
  /** Stray </p> on the opening line. */
  int first;

  /**
   * Summary here.
   *
   * <p>Paragraph text</b> with a stray end tag.
   */
  int second;

  /**
   * Summary with an open {@code tag
   * on two lines.
   */
  int third;

  /** Open inline 😀 {@link Missing */
  int fourth;

  /**
   * Summary with an open comment <!-- never closed
   */
  int fifth;

  /** Content on the opening line, then {@code open
   * @param x </p> not a parameter
   * @return one
   * @return two
   */
  public int sixth(int y) {
    return y;
  }

  /**
   * Emoji 😀 </p> before the stray tag.
   */
  void seventh() {
    int local = 1;
    /** Misplaced </p> comment. */
    int other = 2;
  }
}
