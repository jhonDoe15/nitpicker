package fixtures.checkstyle;

/** Fixture class. */
public class JavadocReturns {
  /**   * Summary.   * </p>   */
  int first;

  /**   * Summary </p>.   */
  int second;

  /** Opening line </p>   * Next.   */
  int third;

  /**   * Open {@code x   */
  int fourth;

  /**   * Open <!-- x   */
  int fifth;

  /**
   * Summary.   * </p>
   */
  int sixth;

  /**   * Summary.   *   * é😀 </p> y   */
  int seventh;

  /**   * Open {@code x */
  int eighth;
}
