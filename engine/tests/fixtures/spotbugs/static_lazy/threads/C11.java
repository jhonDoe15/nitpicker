package threads;
class C11 { void s() { synchronized (this) { } }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
