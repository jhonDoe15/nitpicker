package app;
public class N11 {
  public lib.Other impossible() { Object o = new lib.Base(); return (lib.Other) o; }
  public boolean impossibleInstanceof() { Object o = new lib.Base(); return o instanceof lib.Other; }
  public Sub unconfirmed(Object o) { return (Sub) o; }
  public boolean vacuous(Sub s) { return s instanceof lib.Base; }
  public Sub fromBase(lib.Base b) { return (Sub) b; }
  public SB controlCast() { Object o = new SA(); return (SB) o; }
  public boolean controlInstanceof() { Object o = new SA(); return o instanceof SB; }
  public Runnable sideways(Sub s) { return (Runnable) s; }
  public static class SA { }
  public static class SB { }
}
