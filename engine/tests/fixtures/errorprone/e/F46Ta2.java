package e;

import com.google.common.truth.*;

class F46Ta2 {
  static class MyVerb extends StandardSubjectBuilder {
    public Subject that(Number n) { return null; }
    public Subject that(Comparable<?> c) { return null; }
  }

  void f(MyVerb verb, String expectedStr, char actualChar, boolean actualBool, int actualInt) {
    verb.that(expectedStr).isEqualTo(actualChar);
  }
  void g(MyVerb verb, String expectedStr, char actualChar, boolean actualBool, int actualInt) {
    verb.that(expectedStr).isEqualTo(actualBool);
  }
  void h(MyVerb verb, String expectedStr, char actualChar, boolean actualBool, int actualInt) {
    verb.that(expectedStr).isEqualTo(actualInt);
  }
}
