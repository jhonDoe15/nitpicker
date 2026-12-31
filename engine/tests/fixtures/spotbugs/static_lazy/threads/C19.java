package threads;
class C19 { private static void p() { synchronized (C19.class) { x = null; } }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
