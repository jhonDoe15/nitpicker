package app;
public class N10 {
  public boolean viaLib() { return String.class.isAnnotationPresent(lib.Mark.class); }
  public boolean viaLocal() { return String.class.isAnnotationPresent(Local.class); }
}
