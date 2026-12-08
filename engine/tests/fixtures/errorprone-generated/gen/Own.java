package gen;

class Own {
  @gen.Generated(note = "by hand")
  boolean noValue(Integer a, Integer b) {
    return a == b;
  }

  @gen.Generated(value = {})
  boolean emptyValue(Integer a, Integer b) {
    return a == b;
  }

  @gen.Generated("tool")
  enum Kind {
    ONE;

    boolean same(Integer a, Integer b) {
      return a == b;
    }
  }
}
