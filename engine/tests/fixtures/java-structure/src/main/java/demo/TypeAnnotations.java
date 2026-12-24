package demo;
class TypeAnnotations<T extends java.util.@Nullable List<@Size(max=3) String>> extends base.@Nullable Base<String> {
  void a1(List<@Size(max = 3) String> x) {}
  void a2(List<@Size( 3 ) String> x) {}
  void a3(List<@Size() String> x) {}
  void a4(List<@Size(max=3,min=1+2, message="a\tb \u0041 é", c='\n', k=String.class, arr={1,2}, e={}, n=@Inner(x=1), l=3L, f=1.0f, d=1.50, h=0xFF, b=true, neg=-1, s={"a", "b"}, q=Foo.BAR, t=(1), u=a?1:2, ca=(int)3) String> x) {}
  void a5(List<@javax.validation.Size(max=3) String> x) {}
  void a6(List<@Size(max=3) @Nullable String> x) {}
  void a7(List<@Size (/*c*/max=3) String> x) {}
  void a8(List<@A({ "x" }) String> x) {}
  void b1(java.util.@Nullable List<String> x) {}
  void b2(java.util.@Nullable List x) {}
  void b3(java.util.@Nullable @Other(1) List<String>[] x) {}
  void b4(java.util.Map.@Nullable Entry<String, java.lang.@Nullable String> x) {}
  void b5(java.util.Map<String,String>.@Nullable Entry x) {}
  void b6(Outer<String>.@Nullable Inner<@Nullable String> x) {}
  void b7(@Nullable Outer.@Other Inner x) {}
  void b8(List<@Nullable Outer.Inner> x) {}
  void c1(String @Nullable [] x) {}
  void c2(String @Nullable [] @Other [] x) {}
  void c3(String [] @Other [] x) {}
  void c4(@Nullable String @Nullable [] x) {}
  void c5(String @Nullable ... x) {}
  void c19(String @Kind(of = int[].class) ... x) {}
  void c6(String @Nullable [] @Other ... x) {}
  void c7(String x @Nullable []) {}
  void c8(String @Nullable [] x @Other []) {}
  void c9(List<String @Nullable []> x) {}
  void c10(String @Nullable @Size(max=3) [] x) {}
  void c11(List<@Nullable String @Nullable [] []> x) {}
  void c12(int @Nullable [] x, java.util.@Nullable List<String> @Nullable [] y) {}
  void c13(List<@Nullable String[]> x) {}
  void d1(List<@Nullable ? extends Foo> x) {}
  void d2(List<@Nullable ?> x) {}
  void d3(List<@Nullable ? super @Nullable Foo> x) {}
  void d4(List<@Size(max=3) @Nullable ? extends @Nullable Foo> x) {}
  void d5(List<? extends @Nullable Foo> x) {}
  void e1(T x, T @Nullable [] y, @Nullable T z) {}
  void c14(List<String[]> @Nullable [] x, List<int[][]> y) {}
  void c15(String @Nullable [] @Other [] x @Size(1) [] @Size(2) []) {}
  void c16(List<String>... x) {}
  void c17(java.util.@Nullable List<String @Other []> @Nullable ... x) {}
  void c18(@Nullable String @Nullable /* note */ [ ] x) {}
  void d6(List<? super Foo> x, Map<?, ? extends @Nullable Foo[]> y) {}
  void d7(List<? super @Nullable Foo @Other []> x) {}
  void f1(List<@Size(max = Limits.A + 1 << 2, on = !true, name = "a" + "b" + C, neg = -0x1, l = -5L, f = .5f) String> x) {}
  void f2(java . util . @Nullable
      List<String> x) {}
  void f3(java.util.Map.Entry<String, demo.@Nullable @Size(max=3) Foo> x) {}
  <U extends @Nullable Foo> void e2(U x, List<@Nullable U> y, U @Nullable ... z) {}
  <U extends @Size(max=3) Foo> void e3(U x) {}
  <@Nullable U extends java.util.@Nullable List<String>> void e4(U x) {}
}

class Parent extends demo.@Nullable @Size(max=3) Base {
}
class Second extends @Nullable Base {
}
record Rec(java.util.@Nullable List<String> x, String @Nullable ... y) {
  Rec {}
}
