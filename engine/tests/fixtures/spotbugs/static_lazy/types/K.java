package types;
import java.util.*;
class K {
 static StringBuilder x0; static void m0() throws Exception { if (x0 == null) { x0 = new StringBuilder(); x0.append("x"); } } // StringBuilder
 static Map<String,String> x1; static void m1() throws Exception { if (x1 == null) { x1 = new HashMap<>(); x1.put("a","b"); } } // Map<String,String>
 static Properties x2; static void m2() throws Exception { if (x2 == null) { x2 = new Properties(); x2.setProperty("a","b"); } } // Properties
 static Date x3; static void m3() throws Exception { if (x3 == null) { x3 = new Date(); x3.setTime(3); } } // Date
 static BitSet x4; static void m4() throws Exception { if (x4 == null) { x4 = new BitSet(); x4.set(3); } } // BitSet
 static Object x5; static void m5() throws Exception { if (x5 == null) { x5 = new ArrayList<String>(); x5.hashCode(); } } // Object
 static Collection<String> x6; static void m6() throws Exception { if (x6 == null) { x6 = new ArrayList<>(); x6.add("a"); } } // Collection<String>
 static Iterable<String> x7; static void m7() throws Exception { if (x7 == null) { x7 = new ArrayList<>(); x7.iterator(); } } // Iterable<String>
 static int[] x8; static void m8() throws Exception { if (x8 == null) { x8 = new int[3]; x8[0]=1; } } // int[]
 static Thread x9; static void m9() throws Exception { if (x9 == null) { x9 = new Thread(); x9.start(); } } // Thread
 static AbstractMap<String,String> x10; static void m10() throws Exception { if (x10 == null) { x10 = new HashMap<>(); x10.put("a","b"); } } // AbstractMap<String,String>
 static java.io.File x11; static void m11() throws Exception { if (x11 == null) { x11 = new java.io.File("a"); x11.mkdir(); } } // java.io.File
 static Set<String> x12; static void m12() throws Exception { if (x12 == null) { x12 = new HashSet<>(); x12.add("a"); } } // Set<String>
 static Deque<String> x13; static void m13() throws Exception { if (x13 == null) { x13 = new ArrayDeque<>(); x13.add("a"); } } // Deque<String>
 static Random x14; static void m14() throws Exception { if (x14 == null) { x14 = new Random(); x14.nextInt(); } } // Random
 static java.text.DateFormat x15; static void m15() throws Exception { if (x15 == null) { x15 = new java.text.SimpleDateFormat(); x15.setLenient(true); } } // java.text.DateFormat
 static Mine x16; static void m16() throws Exception { if (x16 == null) { x16 = new Mine(); x16.go(); } } // Mine
 static MyMap x17; static void m17() throws Exception { if (x17 == null) { x17 = new MyMap(); x17.put("a","b"); } } // MyMap
 static Iterator<String> x18; static void m18() throws Exception { if (x18 == null) { x18 = new ArrayList<String>().iterator(); x18.next(); } } // Iterator<String>
 static java.util.List x19; static void m19() throws Exception { if (x19 == null) { x19 = new ArrayList(); x19.add("a"); } } // java.util.List
 static java.util.function.Function<String,String> x20; static void m20() throws Exception { if (x20 == null) { x20 = new Fn(); x20.apply("a"); } } // java.util.function.Function<String,String>
 static java.awt.event.ActionListener x21; static void m21() throws Exception { if (x21 == null) { x21 = new Al(); x21.actionPerformed(null); } } // java.awt.event.ActionListener
 static java.awt.Point x22; static void m22() throws Exception { if (x22 == null) { x22 = new java.awt.Point(); x22.translate(1,1); } } // java.awt.Point
 static java.applet.Applet x23; static void m23() throws Exception { if (x23 == null) { x23 = new java.applet.Applet(); x23.init(); } } // java.applet.Applet
 static javax.naming.Context x24; static void m24() throws Exception { if (x24 == null) { x24 = new javax.naming.InitialContext(); x24.close(); } } // javax.naming.Context
 static org.w3c.dom.Node x25; static void m25() throws Exception { if (x25 == null) { x25 = mkn(); x25.getNodeName(); } } // org.w3c.dom.Node
 static Class<?> x26; static void m26() throws Exception { if (x26 == null) { x26 = new Object().getClass(); x26.getName(); } } // Class<?>
 static org.w3c.dom.Node mkn() { return null; }
}
class Mine { int k; void go() { k++; } }
class MyMap extends HashMap<String,String> { }
class Fn implements java.util.function.Function<String,String> { public String apply(String a) { return a; } }
class Al implements java.awt.event.ActionListener { public void actionPerformed(java.awt.event.ActionEvent e) { } }
