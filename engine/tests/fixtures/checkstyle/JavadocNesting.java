package fixtures.checkstyle;

/** Fixture class. */
public class JavadocNesting {
  /**
   * Bold <b>x</i></b> here.
   */
  int c1;

  /**
   * Pre <pre>x </p></pre> here.
   */
  int c2;

  /**
   * Nest <i><b>x</i></b> is fine.
   */
  int c3;

  /**
   * Only <b>x</i> here.
   */
  int c4;

  /**
   * List <ul><li>x</i></li></ul> here.
   */
  int c5;

  /**
   * Para <p>x</b> here.
   */
  int c6;

  /**
   * Bold <b>x</p></b> here.
   */
  int c7;

  /** Opening <b>x</i></b> here. */
  int c8;

  /**
   * Upper <B>x</i></B> here.
   */
  int c9;

  /**
   * Two <b><i>x</u></i></b> here.
   */
  int c10;

  /**
   * Bold <b>x
   * </i></b> here.
   */
  int c11;

  /**
   * Table <table><tr><td>x</b></td></tr></table> here.
   */
  int c12;

  /**
   * Case <b>x</B> is fine.
   */
  int c13;

  /**
   * Li <li>x</b> here.
   */
  int c14;

  /**
   * Bold <b>x <p>y</i></b> here.
   */
  int c15;

  /**
   * Li <ul><li>x</b></ul> here.
   */
  int c16;

  /**
   * P <p>x</i></p> here.
   */
  int c17;

  /**
   * Summary.
   *
   * @return <b>x</i></b> y
   */
  int c18() {
    return 0;
  }

  /**
   * Bold <b>x
   *
   * @return y</b>
   */
  int c19() {
    return 0;
  }

  /**
   * Link {@link Object <b>x} y</b> z.
   */
  int c20;

  /**
   * Bold <b>x {@custom y} </i> z</b>.
   */
  int c21;

  /**
   * Summary <i><b>x</i></b> z.
   *
   * <p>Second <ul><li>x</b></ul> para.
   */
  int c22;

  /**
   * Bold <b>x</i>.
   *
   * <p>Para <i>y</b> z.
   */
  int c23;

  /**
   * Para text.
   *
   * <p><b>x</p></b>
   */
  int c24;
}
