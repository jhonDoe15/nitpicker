package lib;
public class Api {
  public String plain() { return null; }
  public @lib.t.NonNull String typed() { return ""; }
  public @lib.d.NonNull String decl() { return ""; }
  public @lib.t.NonNull String[] typedArray() { return null; }
  public String @lib.t.NonNull [] typedArrayItself() { return null; }
  public <T> T generic() { return null; }
  public String plainField;
  public @lib.t.NonNull String typedField = "";
  public @lib.d.NonNull String declField = "";
  public @lib.d.NonNull @lib.d.Nullable String bothField = "";
}
