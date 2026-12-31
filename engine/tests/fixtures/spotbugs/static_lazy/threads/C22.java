package threads;
class C22 extends C10 { 
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
