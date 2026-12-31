package one; import java.io.*;
class D1 { boolean g; private OutputStream fo = new ByteArrayOutputStream(); private final OutputStream po = new ByteArrayOutputStream(); void go(OutputStream o) throws IOException { } ByteArrayOutputStream mk() { return null; }
 String m0() throws IOException { OutputStream out = new ByteArrayOutputStream(); return out.toString(); }
 String m1() throws IOException { OutputStream out = new ByteArrayOutputStream(); go(out); return out.toString(); }
 String m2() throws IOException { OutputStream out = new ByteArrayOutputStream(); try { go(out); } catch (IOException e) { return ""; } return out.toString(); }
 String m3() throws IOException { Object out = new ByteArrayOutputStream(); return out.toString(); }
 String m4() throws IOException { OutputStream out = g ? new ByteArrayOutputStream() : null; return out.toString(); }
 String m5() throws IOException { OutputStream out = g ? new ByteArrayOutputStream() : new FileOutputStream("a"); return out.toString(); }
 String m6() throws IOException { OutputStream out = mk(); return out.toString(); }
 String m7() throws IOException { return fo.toString(); }
 String m8() throws IOException { return po.toString(); }
 String m9() throws IOException { return new ByteArrayOutputStream().toString(); }
 String m10() throws IOException { OutputStream out = new ByteArrayOutputStream(); return String.valueOf(out); }
 String m11() throws IOException { OutputStream out = new ByteArrayOutputStream(); return "" + out; }
 String m12() throws IOException { CharSequence s = "a"; return s.toString(); }
 String m13() throws IOException { Object s = "a"; return new String(((String) s).getBytes()); }
 String m14() throws IOException { OutputStream out; if (g) out = new ByteArrayOutputStream(); else out = new ByteArrayOutputStream(1); return out.toString(); }
 String m15() throws IOException { OutputStream out = new MyB(); return out.toString(); }
 String m16() throws IOException { MyB out = new MyB(); return out.toString(); }
 String m17() throws IOException { MyB out = new MyC(); return out.toString(); }
 String m18() throws IOException { OutputStream out = new MyC(); return out.toString(); }
}
class MyB extends ByteArrayOutputStream { }
class MyC extends MyB { public String toString() { return ""; } }
