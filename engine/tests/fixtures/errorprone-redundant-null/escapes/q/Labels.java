package q;

public class Labels {
  public final String accented = "\u00e1";
  @lib.d.NonNull public String name = "n\u00e1me";

  public String plain() {
    return "caf\u00e9";
  }
}
