package lib;

import java.lang.annotation.ElementType;
import java.lang.annotation.Target;
import java.util.List;

public class Marked<T> {
  @Target(ElementType.TYPE_USE)
  public @interface Use {}

  @Target(ElementType.PARAMETER)
  public @interface Place {}

  @Deprecated(forRemoval = true)
  public void on(@Use String text) {}

  @Deprecated(forRemoval = true)
  public void inside(List<@Use String> texts) {}

  @Deprecated(forRemoval = true)
  public void place(@Place String text) {}

  public void raw(@Use T value) {}
}
