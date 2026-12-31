package nesting;
public class B05 { static int a, b, c, d, e;
 protected static class N {

 void pk() { a = 1; } // pkg
 private void pv() { b = 1; } // priv
 synchronized void sy() { c = 1; } // sync
 public void pu() { d = 1; } // pub
 protected void pr() { e = 1; } // prot
}}
