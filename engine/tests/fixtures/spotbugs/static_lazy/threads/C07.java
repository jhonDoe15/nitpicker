package threads;
class C07 { void w() throws Exception { x.notify(); }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
