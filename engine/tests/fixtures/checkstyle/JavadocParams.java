package fixtures.checkstyle;

/** Fixture class. */
public class JavadocParams {
  /**
   * Summary.
   *
   * @param <T
   */
  void first() {}

  /**
   * Summary.
   *
   * @param <T> kind of thing.
   */
  void second() {}

  /**
   * Summary.
   *
   * @param <T,U> kinds of things.
   */
  void third() {}

  /**
   * Summary.
   *
   * @param <
   */
  void fourth() {}

  /**
   * Summary.
   *
   * @param <T extends Number> bound.
   */
  void fifth() {}
}
