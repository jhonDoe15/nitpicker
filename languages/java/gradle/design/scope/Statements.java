package nitpicker.designfacts.scope;

import com.sun.source.tree.*;
import java.util.*;
import nitpicker.designfacts.syntax.Nullable;

public final class Statements {
  private final Map<Tree, String> places = new IdentityHashMap<>();
  private final Set<Tree> joined = Collections.newSetFromMap(new IdentityHashMap<>());
  private int lists;
  private int index;

  public void enter(Tree holder, @Nullable List<? extends StatementTree> statements) {
    if (statements != null && !joined.contains(holder)) {
      index = 0;
      lists++;
      walk(statements);
    }
  }

  public @Nullable String placeOf(Tree call) {
    return places.get(call);
  }

  private void walk(List<? extends StatementTree> statements) {
    for (StatementTree statement : statements) {
      if (statement instanceof TryTree attempt) {
        join(attempt.getBlock());
        join(attempt.getFinallyBlock());
      } else if (!(statement instanceof EmptyStatementTree)) {
        if (statement instanceof ExpressionStatementTree plain) {
          places.put(plain.getExpression(), lists + ":" + index);
        }
        index++;
      }
    }
  }

  private void join(@Nullable BlockTree block) {
    if (block != null) {
      joined.add(block);
      walk(block.getStatements());
    }
  }
}
