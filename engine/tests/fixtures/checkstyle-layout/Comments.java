import a.Aa;
import a.Bb;
import a.Cc;
import a.Dd;
import a.Ee;
import a.Ff;

/**
 * Doc with {@link java.base/java.util.List} and {@link my.mod/a.Aa#m(int) text}.
 *
 * {@snippet :
 *   Bb b = new Bb(); // @link substring="Bb" target="Bb"
 *   if (a < b) { c(); }
 * }
 *
 * {@snippet file="A.java" region="r"}
 *
 * @see java.base/java.util.Map
 * @see Cc#n(Dd)
 */
class Comments {
  /**
   * Snippet with a body in braces.
   *
   * {@snippet lang=java :
   *   void m() {
   *     {@code x}
   *   }
   * }
   *
   * @param a first
   *   second
   *      third
   * @return {@link Ee}
   *  more
   */
  int m(int a) {
    return a;
  }

  /** Stray \ and # and `x` in text, a < b, 5 < 6. {@link #m(int) } */
  void s() {
  }

  /** {@link Ff#a b c}. */
  void t() {
  }

  /**
   * References.
   *
   * @see "text"
   * @see <a href="x">y</a>
   * @throws Ff when
   *         it fails
   */
  void u() {
  }

  /** {@snippet : no end */
  void v() {
  }

  /** {@value #A} {@value A.b#C} {@index "a b" c} {@return x}. */
  void w() {
  }
}
