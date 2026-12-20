package fp;

public class Models {
  public enum Shade { Pale, Medium }

  public enum Plain { Alpha, Beta }

  public enum Printed { First, Second }

  public enum Held { Left, Right }

  public static class ShelfConfig {
    public String shelf_label;
    public Held heldSide;
    private String private_note;
  }

  public static class Unbound {
    public String shelf_label;
  }

  public static class Annotated {
    @com.google.gson.annotations.SerializedName("x")
    public String mapped_value;
    public String other_value;
  }

  public static class Exposed {
    @com.google.gson.annotations.Expose
    public String exposed_name;
  }

  public static class Local {
    public String shelf_label;
    public static String Static_Name;
  }
}
