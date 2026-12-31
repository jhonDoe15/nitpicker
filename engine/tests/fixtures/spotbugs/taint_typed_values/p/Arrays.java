package p;
class Arrays { org.slf4j.Logger l;
void a() { l.info("x {}", new int[] {1}); }
void b() { l.info("x {}", new int[3]); }
void c() { l.info("x {}", new String[3]); }
void d() { l.info("x {}", new int[3][3]); }
void e() { l.info("x {}", new String[3][3]); }
void f() { l.info("x {}", new char[] {'a'}); }
void g() { l.info("x {}", new int[][] {{1}}); }
void h() { l.info("x {}", (Object) new Integer[] {1}); }
void i() { l.info("x {}", new long[0]); }
void j() { int[] v = {1, 2}; l.info("x {}", v); }
}
