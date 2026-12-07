package fixtures.checkstyle;

/** Fixture class. */
public class JavadocAttributes {
  /**
   * Quote <a href="x>link</a> here.
   */
  int e1;

  /**
   * Single <a href='x>link</a> here.
   */
  int e2;

  /**
   * Quote across lines <a href="x
   * y">link</a> here.
   */
  int e3;

  /**
   * No space <a href="x"title="y">link</a> here.
   */
  int e4;

  /**
   * Lt <a href=<x>link</a> here.
   */
  int e5;

  /**
   * Slash <a href=x/>y</a> here.
   */
  int e6;

  /**
   * Mixed <a href="x" title='y>z</a> here.
   */
  int e7;

  /**
   * Later quote <a href="x>y</a> "q" here.
   */
  int e8;

  /**
   * Across a tag <a href="x
   *
   * @return y">z</a> w.
   */
  int e9() {
    return 0;
  }

  /**
   * Brace <a href="x}">z</a> here.
   */
  int e10;

  /**
   * Void <img src="x/> here.
   */
  int e11;

  /**
   * Slash inside <a href="x/y>t</a> here.
   */
  int e12;

  /**
   * Slash space <a href="x/ y>t</a> here.
   */
  int e13;

  /**
   * Then text <a href="x"y z>t</a> here.
   */
  int e14;

  /**
   * Two quotes <a href='x'"y">t</a> here.
   */
  int e15;

  /**
   * Name after <a href="x
   * y"z>t</a> here.
   */
  int e16;

  /**
   * Lt inside <a href=x<y>t</a> here.
   */
  int e17;

  /**
   * Equals <a href=x=y>t</a> here.
   */
  int e18;

  /**
   * Equals after <a href="x"=y>t</a> here.
   */
  int e19;

  /**
   * Open quote <a href="x
   * y>t</a> here.
   */
  int e20;

  /**
   * Self close <a href="x/>y</a> here.
   */
  int e21;

  /**
   * Void <img src=x/> here.
   */
  int e22;

  /**
   * Lt quoted <a href="a<b">y</a> here.
   */
  int e23;

  /**
   * Quoted self close <a href="x"/> here.
   */
  int e24;

  /**
   * Single then <a href='x'y="z">t</a> here.
   */
  int e25;
}
