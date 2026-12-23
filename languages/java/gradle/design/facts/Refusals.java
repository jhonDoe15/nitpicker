package nitpicker.designfacts.facts;

import com.sun.source.tree.*;
import java.util.*;
import nitpicker.designfacts.*;
import nitpicker.designfacts.model.*;

final class Refusals {
  private static final Set<String> REFUSALS =
      Set.of("UnsupportedOperationException", "NotImplementedException");

  private Refusals() {}

  static boolean refuses(MethodInfo method) {
    BlockTree block = method.tree == null ? null : method.tree.getBody();
    if (block == null || block.getStatements().size() != 1) {
      return false;
    }
    if (!(block.getStatements().get(0) instanceof ThrowTree thrown
        && Names.unparen(thrown.getExpression()) instanceof NewClassTree creation)) {
      return false;
    }
    String type = Names.typeText(creation.getIdentifier());
    return REFUSALS.contains(type.substring(type.lastIndexOf('.') + 1));
  }
}
