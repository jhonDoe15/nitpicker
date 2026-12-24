package nitpicker.designfacts.syntax;

import com.sun.source.tree.BlockTree;
import com.sun.source.tree.BreakTree;
import com.sun.source.tree.CaseTree;
import com.sun.source.tree.ExpressionStatementTree;
import com.sun.source.tree.LiteralTree;
import com.sun.source.tree.ReturnTree;
import com.sun.source.tree.StatementTree;
import com.sun.source.tree.ThrowTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.YieldTree;
import java.util.List;
import java.util.Map;

public final class YesNo {
  private YesNo() {}

  public static Map<String, Object> marked(
      Map<String, Object> decision, List<? extends CaseTree> cases) {
    boolean selects = cases.stream().anyMatch(YesNo::selects);
    decision.put("selects", selects ? Boolean.TRUE : null);
    return decision;
  }

  public static boolean fallsThrough(CaseTree entry) {
    return entry.getCaseKind() == CaseTree.CaseKind.STATEMENT && entry.getStatements().isEmpty();
  }

  private static boolean selects(CaseTree entry) {
    Tree body =
        entry.getCaseKind() == CaseTree.CaseKind.RULE
            ? entry.getBody()
            : only(entry.getStatements());
    boolean empty = body instanceof BlockTree block && block.getStatements().isEmpty();
    Tree statement = body instanceof BlockTree block ? only(block.getStatements()) : body;
    return !(fallsThrough(entry)
        || empty
        || statement instanceof ThrowTree
        || statement instanceof BreakTree
        || answers(statement));
  }

  private static boolean answers(@Nullable Tree statement) {
    return answerOf(statement) instanceof LiteralTree literal
        && literal.getValue() instanceof Boolean;
  }

  private static @Nullable Tree only(List<? extends StatementTree> statements) {
    return statements.size() == 1 ? statements.get(0) : null;
  }

  private static @Nullable Tree answerOf(@Nullable Tree body) {
    Tree answer = body;
    if (body instanceof ReturnTree returned) {
      answer = returned.getExpression();
    } else if (body instanceof YieldTree yielded) {
      answer = yielded.getValue();
    } else if (body instanceof ExpressionStatementTree statement) {
      answer = statement.getExpression();
    }
    return answer == null ? null : Names.unparen(answer);
  }
}
