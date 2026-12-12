package probes;

import static com.google.common.truth.Truth.assertThat;

class ThrowableRoot {
  static class ExpectedError extends RuntimeException {
    static final Object CODE = 1;
    static ExpectedError make() { return null; }
    Object value;
  }
  static class ExpectedThing {
    static final Object CODE = 1;
  }

  void f(Object actual) {
    assertThat(ExpectedError.CODE).isEqualTo(actual);
    assertThat(ExpectedError.make().value).isEqualTo(actual);
    assertThat(ExpectedThing.CODE).isEqualTo(actual);
    assertThat(probes.ThrowableRoot.ExpectedThing.CODE).isEqualTo(actual);
  }
}
