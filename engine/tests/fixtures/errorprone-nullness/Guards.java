package nullness;


class Guards {
  String a(Object x) {
    return switch (x) {
      case Integer i when x.hashCode() > 0 -> "a";
      case String s -> { Object y = x; yield "b"; }
      default -> { Object z = x; yield "c"; }
    };
  }
  String b(Object x, Object w) {
    switch (x) {
      case Integer i when w.hashCode() > 0 -> { return "a" + w; }
      case String s -> { Object y = w; return "b"; }
      default -> { Object z = w; return "c"; }
    }
  }
  String c(Object x, Object w) {
    switch (x) {
      case String s -> { Object y0 = w; return "b"; }
      case Integer i when w.hashCode() > 0 -> { return "a" + w; }
      default -> { Object z = w; return "c"; }
    }
  }
  String d(Object x, Object w) {
    switch (x) {
      case Integer i when w == null -> { Object q = w; return "a"; }
      case String s -> { Object y = w; return "b"; }
      default -> { Object z = w; return "c"; }
    }
  }
  String e(Object x, Object w) {
    switch (x) {
      case Integer i when i > 0 && w != null -> { Object q = w; return "a"; }
      default -> { Object z = w; return "c"; }
    }
  }
}
