package nitpicker.kotlinpsi.facts.tree;

import java.util.List;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;

public final class Frames {
  public static final String CLASS = "class";
  public static final String OBJECT = "object";
  public static final String FUNCTION = "fun";
  public static final String LAMBDA = "lambda";
  public static final String CONSTRUCTOR = "<init>";
  public static final String QUALIFIED = "qualified";
  public static final String ID = "frameId";

  private Frames() {}

  public static List<Object> scopes(@Nullable Frame frame) {
    return frame == null ? List.of() : frame.chain();
  }

  public static @Nullable Frame nearest(@Nullable Frame frame, String kind) {
    return frame == null ? null : frame.nearest(kind);
  }

  public static @Nullable Object valueOf(@Nullable Frame frame, String key) {
    return frame == null ? null : frame.data().get(key);
  }

  public static @Nullable Object ownerOf(@Nullable Frame frame) {
    return valueOf(nearest(frame, CLASS), QUALIFIED);
  }
}
