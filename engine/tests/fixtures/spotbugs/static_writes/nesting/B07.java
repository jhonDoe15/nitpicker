package nesting;
public class B07 { static int a, b, c, d, e;
 Object z() { class L {

 void pk() { a = 1; } // pkg
 private void pv() { b = 1; } // priv
 synchronized void sy() { c = 1; } // sync
 public void pu() { d = 1; } // pub
 protected void pr() { e = 1; } // prot
} return new L();}}
