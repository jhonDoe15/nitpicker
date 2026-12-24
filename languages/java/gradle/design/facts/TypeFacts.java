package nitpicker.designfacts.facts;

import com.sun.source.tree.AssignmentTree;
import com.sun.source.tree.BlockTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.ExpressionStatementTree;
import com.sun.source.tree.ExpressionTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ModifiersTree;
import com.sun.source.tree.NewClassTree;
import com.sun.source.tree.StatementTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import javax.lang.model.element.Modifier;
import nitpicker.designfacts.model.FieldInfo;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.resolve.Project;
import nitpicker.designfacts.syntax.Names;
import nitpicker.designfacts.syntax.Nullable;

public final class TypeFacts {
  private final Mutability mutability;
  private final Project project;

  public TypeFacts(Mutability mutability, Project project) {
    this.mutability = mutability;
    this.project = project;
  }

  public Map<String, Object> build(TypeInfo type) {
    Map<String, Object> map = new LinkedHashMap<>();
    map.put("id", type.id());
    map.put("file", type.unit.file);
    map.put("name", type.name.simple());
    map.put("line", type.unit.line(type.tree));
    map.put("kind", type.designKind());
    map.put("exported", type.exported());
    map.put("fields", fields(type));
    map.put("supertypes", supertypes(type));
    map.put(
        "adorned", ("class".equals(type.designKind()) && adds(type.tree)) ? Boolean.TRUE : null);
    map.put("cases", type.isEnum() ? type.cases : null);
    return map;
  }

  private List<Map<String, Object>> fields(TypeInfo type) {
    List<Map<String, Object>> fields = new ArrayList<>();
    for (FieldInfo field : type.fields) {
      if (!field.isStatic) {
        Map<String, Object> entry = new LinkedHashMap<>();
        entry.put("name", field.name);
        entry.put("mutable", mutability.isMutable(type, field) ? Boolean.TRUE : null);
        entry.put("private", field.isPrivate() ? Boolean.TRUE : null);
        fields.add(entry);
      }
    }
    return fields;
  }

  private @Nullable List<String> supertypes(TypeInfo type) {
    project.link(type);
    Set<String> ids = new LinkedHashSet<>();
    for (TypeInfo parent : type.relations.supers) {
      ids.add(parent.id());
    }
    return ids.isEmpty() ? null : List.copyOf(ids);
  }

  private static boolean adds(ClassTree tree) {
    return tree.getExtendsClause() != null
        || !tree.getImplementsClause().isEmpty()
        || wired(tree.getModifiers())
        || tree.getMembers().stream().anyMatch(TypeFacts::memberAdds);
  }

  private static boolean memberAdds(Tree member) {
    if (member instanceof VariableTree field) {
      return wired(field.getModifiers())
          || field.getModifiers().getFlags().contains(Modifier.STATIC)
          || built(field.getInitializer());
    }
    if (member instanceof MethodTree method) {
      return wired(method.getModifiers())
          || method.getParameters().stream().anyMatch(param -> wired(param.getModifiers()))
          || (method.getName().contentEquals("<init>") && !assignsOnly(method));
    }
    return member instanceof BlockTree;
  }

  private static boolean wired(ModifiersTree modifiers) {
    return modifiers.getFlags().contains(Modifier.SYNCHRONIZED)
        || modifiers.getAnnotations().stream()
            .anyMatch(
                annotation -> !String.valueOf(annotation.getAnnotationType()).endsWith("Override"));
  }

  private static boolean built(@Nullable ExpressionTree written) {
    Tree value = written == null ? null : Names.unwrap(written);
    return value instanceof NewClassTree || value instanceof MethodInvocationTree;
  }

  private static boolean assignsOnly(MethodTree constructor) {
    BlockTree body = constructor.getBody();
    return body == null || body.getStatements().stream().allMatch(TypeFacts::assigns);
  }

  private static boolean assigns(StatementTree statement) {
    if (!(statement instanceof ExpressionStatementTree plain)) {
      return false;
    }
    if (plain.getExpression() instanceof MethodInvocationTree call) {
      return call.getArguments().isEmpty()
          && "super".equals(Names.typeText(call.getMethodSelect()));
    }
    return plain.getExpression() instanceof AssignmentTree assigned
        && assigned.getExpression() instanceof IdentifierTree;
  }
}
