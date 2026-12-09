package p;

class C2Multi {
  Thing f() {
    return Thing.newBuilder()
        .a(1)
        // a comment . with a dot
        .s("x.y")
        .a(3) /* c.d */ .a(4).a(5)
        .a(6)
        .a(7)
        .a(8)
        .build();
  }
}
