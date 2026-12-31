package threads;
class C17 { static Object z; synchronized static void s() { }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
