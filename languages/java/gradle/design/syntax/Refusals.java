package nitpicker.designfacts.syntax;

import com.sun.source.tree.*;
import java.util.*;

public final class Refusals {
  private static final Set<String> THROWN =
      Set.of("UnsupportedOperationException", "NotImplementedException");

  private Refusals() {}

  public static boolean refuses(@Nullable BlockTree block) {
    if (block == null || block.getStatements().size() != 1) {
      return false;
    }
    if (!(block.getStatements().get(0) instanceof ThrowTree thrown
        && Names.unparen(thrown.getExpression()) instanceof NewClassTree creation)) {
      return false;
    }
    String type = Names.typeText(creation.getIdentifier());
    return THROWN.contains(type.substring(type.lastIndexOf('.') + 1));
  }
}
