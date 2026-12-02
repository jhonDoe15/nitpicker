package p;

public class A {
  static int s;
  static double d;
  static float f;
  static void a() throws java.io.IOException {}
  static void b() throws InterruptedException {}
  static void m() {}

  static void assertPlain29(boolean c) { try { a(); b(); assert c; s = 100; } catch (Exception e) { } }
  static void assertPlain30(boolean c) { try { a(); b(); assert c; s = 1000; } catch (Exception e) { } }
  static void assertMessage29(boolean c) { try { a(); b(); assert c : "bad"; m(); } catch (Exception e) { } }
  static void assertMessage30(boolean c) { try { a(); b(); assert c : "bad"; s = 0; } catch (Exception e) { } }
  static void assertFalse29(boolean c) { try { a(); b(); assert false; s = 0; s = 100; } catch (Exception e) { } }
  static void assertFalse30(boolean c) { try { a(); b(); assert false; s = 0; s = 1000; } catch (Exception e) { } }
  static void ifThrowElse29(boolean c) { try { a(); b(); if (c) throw new IllegalStateException(); else s = 0; m(); s = 0; } catch (Exception e) { } }
  static void ifThrowElse30(boolean c) { try { a(); b(); if (c) throw new IllegalStateException(); else s = 0; s = 0; s = 0; } catch (Exception e) { } }
  static void ifReturnElse29(boolean c) { try { if (c) return; else { a(); b(); s = 0; s = 0; s = 0; s = 0; m(); s = 0; } } catch (Exception e) { } }
  static void ifReturnElse30(boolean c) { try { if (c) return; else { a(); b(); s = 0; s = 0; s = 0; s = 0; s = 0; s = 0; } } catch (Exception e) { } }
  static void hexWraps29(boolean c) { try { a(); b(); s = 0xFFFFFFFF; s = 0; s = 0; s = 0; m(); s = 0; } catch (Exception e) { } }
  static void hexWraps30(boolean c) { try { a(); b(); s = 0xFFFFFFFF; s = 0; s = 0; s = 0; s = 0; s = 0; } catch (Exception e) { } }
  static void negativeDouble29(boolean c) { try { a(); b(); d = -1.5; s = 0; s = 0; s = 0; s = 100; } catch (Exception e) { } }
  static void negativeDouble30(boolean c) { try { a(); b(); d = -1.5; s = 0; s = 0; s = 0; s = 1000; } catch (Exception e) { } }
  static void floatTwo29(boolean c) { try { a(); b(); f = 2f; s = 0; s = 0; s = 0; m(); s = 0; } catch (Exception e) { } }
  static void floatTwo30(boolean c) { try { a(); b(); f = 2f; s = 0; s = 0; s = 0; s = 0; s = 0; } catch (Exception e) { } }
}
