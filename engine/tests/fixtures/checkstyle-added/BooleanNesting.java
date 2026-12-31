class BooleanNesting {
  void f() {
    x = (true) ? a : b;
    x = true ? true : b;
    x = !true ? a : b;
    x = a ? b : (true);
    x = a ? true : (false);
    x = a ? ((true)) : ((false));
    x = (a) ? true : false;
    x = (a ? true : false);
    x = a ? b : true ? c : d;
    x = a ? true : a ? true : false;
    x = a ? (b ? true : false) : c;
    x = (a ? true : false) || b;
    x = true || false;
    x = true == false;
    x = a || b == true || c;
    x = a && b && false && c;
    x = a && (b && false);
    x = a && (b) && (false);
    x = (true || a);
    x = !(a || true);
    x = !(boolean) true;
    x = !f(true);
    x = !(x = true);
    x = a < b == true;
    x = a ? false ? a : b : c;
    x = a || /* c */ true;
    x = a
        || true;
    x = a
        ? true
        : false;
    x = switch (a) { case true -> true; case false -> !true; };
    x = a == true ? 1 : 2;
    x = a[true ? 1 : 0];
    x = true instanceof Boolean == b;
    x = (((true)) || a) == b;
    x = a == b != true != c;
    @A(!true) int y = 0;
    @A(x = a == true) int z = 0;
    @A(true || b) int w = 0;
  }
}
