package threads;
class C13 { static class I { synchronized void s() { } }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
