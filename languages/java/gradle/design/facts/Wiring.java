package nitpicker.designfacts.facts;

import com.sun.source.tree.*;
import javax.lang.model.element.Modifier;
import nitpicker.designfacts.*;
import nitpicker.designfacts.model.*;

final class Wiring {
  private Wiring() {}

  static boolean adds(TypeInfo type, Surface surface) {
    ClassTree tree = type.tree;
    if (tree.getExtendsClause() != null
        || !tree.getImplementsClause().isEmpty()
        || surface.annotated(tree.getModifiers(), type)) {
      return true;
    }
    return tree.getMembers().stream().anyMatch(member -> memberAdds(member, type, surface));
  }

  private static boolean memberAdds(Tree member, TypeInfo type, Surface surface) {
    if (member instanceof VariableTree field) {
      return surface.annotated(field.getModifiers(), type) || built(field.getInitializer());
    }
    if (member instanceof MethodTree method) {
      return surface.annotated(method.getModifiers(), type)
          || (method.getName().contentEquals("<init>") && !assignsOnly(method));
    }
    return member instanceof BlockTree;
  }

  private static boolean built(ExpressionTree value) {
    return value instanceof NewClassTree || value instanceof MethodInvocationTree;
  }

  private static boolean assignsOnly(MethodTree constructor) {
    BlockTree body = constructor.getBody();
    return body == null || body.getStatements().stream().allMatch(Wiring::assigns);
  }

  private static boolean assigns(StatementTree statement) {
    if (!(statement instanceof ExpressionStatementTree plain)) {
      return false;
    }
    if (plain.getExpression() instanceof MethodInvocationTree call) {
      return call.getArguments().isEmpty()
          && Names.typeText(call.getMethodSelect()).equals("super");
    }
    return plain.getExpression() instanceof AssignmentTree assigned
        && assigned.getExpression() instanceof IdentifierTree;
  }
}
