package s;

public class Shapes {
  static class Cls {}
  public static class T1 {
    int f;
    public boolean equals(Object o) { lbl: { return false; } }
  }
  public static class T2 {
    int f;
    public boolean equals(Object o) { lbl: return false; }
  }
  public static class T3 {
    int f;
    public boolean equals(Object o) { { return false; } }
  }
  public static class T4 {
    int f;
    public boolean equals(Object o) { { { return false; } } }
  }
  public static class T5 {
    int f;
    public boolean equals(Object o) { switch (1) { default: return false; } }
  }
  public static class T6 {
    int f;
    public boolean equals(Object o) { switch (o.hashCode()) { default: return false; } }
  }
  public static class T7 {
    int f;
    public boolean equals(Object o) { switch (o.hashCode()) { case 1: return false; default: return false; } }
  }
  public static class T8 {
    int f;
    public boolean equals(Object o) { do { } while (false); return false; }
  }
  public static class T9 {
    int f;
    public boolean equals(Object o) { for (;;) { return false; } }
  }
  public static class T10 {
    int f;
    public boolean equals(Object o) { for (int i = 0; ; i++) { return false; } }
  }
  public static class T11 {
    int f;
    public boolean equals(Object o) { while (true) { return false; } }
  }
  public static class T12 {
    int f;
    public boolean equals(Object o) { if (false) { return true; } return false; }
  }
  public static class T13 {
    int f;
    public boolean equals(Object o) { if (true) { return false; } return true; }
  }
  public static class T14 {
    int f;
    public boolean equals(Object o) { return true ? false : true; }
  }
  public static class T15 {
    int f;
    public boolean equals(Object o) { return false && o != null; }
  }
  public static class T16 {
    int f;
    public boolean equals(Object o) { return o == null && false; }
  }
  public static class T17 {
    int f;
    public boolean equals(Object o) { return !true; }
  }
  public static class T18 {
    int f;
    public boolean equals(Object o) { return false == true; }
  }
  public static class T19 {
    int f;
    public boolean equals(Object o) { return 1 == 2; }
  }
  public static class T20 {
    int f;
    public boolean equals(Object o) { Object p = o; return false; }
  }
  public static class T21 {
    int f;
    public boolean equals(Object o) { o.hashCode(); return false; }
  }
  public static class T22 {
    int f;
    public boolean equals(Object o) { Runnable r = () -> { if (o == null) return; }; return false; }
  }
  public static class T23 {
    int f;
    public boolean equals(Object o) { new Object() { boolean z() { return o == null; } }; return false; }
  }
  public static class T24 {
    int f;
    public boolean equals(Object o) { try { return false; } finally { } }
  }
  public static class T25 {
    int f;
    public boolean equals(Object o) { try { o.hashCode(); } catch (Exception e) { } return false; }
  }
  public static class T26 {
    int f;
    public boolean equals(Object o) { int x = 0; x++; for (int i = 0; i < 3; i++) { } return false; }
  }
  public static class T27 {
    int f;
    public boolean equals(Object o) { var s = switch (o.hashCode()) { default -> 1; }; return false; }
  }
  public static class T28 {
    int f;
    public boolean equals(Object o) { return o instanceof String; }
  }
  public static class T29 {
    int f;
    public boolean equals(Object o) { return o instanceof String s; }
  }
  public static class T30 {
    int f;
    public boolean equals(Object o) { return (o instanceof String); }
  }
  public static class T31 {
    int f;
    public boolean equals(Object o) { return ((Object) o) instanceof Cls; }
  }
  public static class T32 {
    int f;
    public boolean equals(Object o) { return o instanceof Cls[]; }
  }
  public static class T33 {
    int f;
    public boolean equals(Object o) { return !(o instanceof Cls); }
  }
  public static class T34 {
    int f;
    public boolean equals(Object o) { return this != o; }
  }
  public static class T35 {
    int f;
    public boolean equals(Object o) { return o != this ? false : true; }
  }
  public static class T36 {
    int f;
    public boolean equals(Object o) { return o == this ? Boolean.TRUE : Boolean.FALSE; }
  }
  public static class T37 {
    int f;
    public boolean equals(Object o) { if (o == this) { return true; } else { return false; } }
  }
  public static class T38 {
    int f;
    public boolean equals(Object o) { if (o == this) { return false; } else { return true; } }
  }
  public static class T39 {
    int f;
    public boolean equals(Object o) { if (o == this) return true; else return true; }
  }
  public static class T40 {
    int f;
    public boolean equals(Object o) { if (this == o) { return true; } return false; }
  }
  public static class T41 {
    int f;
    public boolean equals(Object o) { if (o != this) return false; return true; }
  }
  public static class T42 {
    int f;
    public boolean equals(Object o) { if (o == this) { ; return true; } return false; }
  }
  public static class T43 {
    int f;
    public boolean equals(Object o) { if (o == this) return true; return false; }
  }
  public static class T44 {
    int f;
    public boolean equals(Object o) { boolean b = o == this; return b; }
  }
  public static class T45 {
    int f;
    public boolean equals(Object o) { return o == this || o == null; }
  }
  public static class T46 {
    int f;
    public boolean equals(Object o) { return o.equals(this); }
  }
  public static class T47 {
    int f;
    public boolean equals(Object o) { return false;  }
  }
  public static class T48 {
    int f;
    public boolean equals(Object o) { return Boolean.FALSE; }
  }
  public static class T49 {
    int f;
    public boolean equals(Object o) { return (false); }
  }
  public static class T50 {
    int f;
    public boolean equals(Object o) { return ((boolean) false); }
  }
  public static class T51 {
    int f;
    public boolean equals(Object o) { assert o != null; return false; }
  }
  public static class T52 {
    int f;
    public boolean equals(Object o) { synchronized (this) { } return false; }
  }
  public static class T53 {
    int f;
    public boolean equals(Object o) { return 0 == 1 ? true : false; }
  }
  public static class T54 {
    int f;
    public boolean equals(Object o) { return null == o; }
  }
  public static class T55 {
    int f;
    public boolean equals(Object o) { return o == null; }
  }
  public static class T56 {
    int f;
    public boolean equals(Object o) { return o == this && o == this; }
  }
  public static class T57 {
    int f;
    public boolean equals(Object o) { return (this == o) ? true : false; }
  }
  public static class T58 {
    int f;
    public boolean equals(Object o) { return this == o == true; }
  }
  public static class T59 {
    int f;
    public boolean equals(Object o) { if (this == o) return true; if (o == null) return false; return false; }
  }
  public static class T60 {
    int f;
    public boolean equals(Object o) { if (o == this) { return true; } else if (o == null) return false; else return true; }
  }
}
