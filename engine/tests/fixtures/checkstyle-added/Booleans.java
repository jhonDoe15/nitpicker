class Booleans {
  boolean a, b;
  boolean x1 = a == true;
  boolean x2 = a != false;
  boolean x3 = !false;
  boolean x4 = a || true;
  boolean x5 = a && false;
  boolean x6 = true == a;
  boolean x7 = true;
  boolean x8 = (true);
  boolean x9 = !(true);
  boolean y1 = !(a == b);
  boolean y2 = a == (true);
  boolean y3 = a ? true : false;
  boolean y4 = a ? true : b;
  boolean y5 = a ? b : false;
  boolean y6 = a == b ? true : false;
  boolean y7 = f(true) == b;
  boolean y8 = f(true) && b;
  boolean y9 = f(a == true);
  boolean z1 = a | true;
  boolean z2 = a ^ true;
  boolean z3 = a & false;
  boolean z4 = a || b || true;
  boolean z5 = true || a || b || false;
  boolean z6 = a == true || b == false;
  boolean z7 = (Boolean) true == a;
  boolean z8 = (a == b) == true;
  boolean z9 = a == b == true;
  boolean w1 = !a == true;
  boolean w2 = !!true;
  boolean w3 = a ? (true) : false;
  boolean w4 = a ? true : f(false);
  boolean w5 = a ? f(false) : f(true);
  int w6 = a ? 1 : 2;
  boolean w7 = a ? true == b : b;
  boolean w8 = true ? a : b;
  boolean w9 = false != b;
  boolean v1 = a = true;
  boolean v2 = a instanceof Boolean == true;
  boolean v3 = a || !true;
  boolean v4 = a == ((true));
  boolean v5 = a ? b ? true : false : false;
  boolean v6 = a ? !true : b;
  boolean v7 = new boolean[]{true} == null;
  boolean v8 = a ? new boolean[]{true} : null;
  boolean v9 = ((a) != ((false)));
  boolean u1 = a ? true && b : b;
  boolean u2 = a ? (Boolean) true : null;
  Boolean u3 = a ? Boolean.TRUE : false;
  @A(true) boolean u4 = a ? true : true;
  boolean u5 = !true == false;
  boolean u6 = (a || true) && b;
  boolean u7 = a ? true : null;
  boolean u8 = a ? "s" : false;
  boolean u9 = a ? 1 : true;
  boolean f(boolean q) {
    if (a == true) return true;
    if (true) { }
    while (true) { }
    for (; true; ) { }
    do { } while (!false);
    a |= true;
    a = b == true ? false : true;
    assert a == true : false;
    java.util.function.Supplier<Boolean> s = () -> true == a;
    s = () -> a ? true : false;
    boolean g = switch (1) { case 1 -> a == true; default -> a ? true : false; };
    return a == false;
  }
}
