package nitpicker.designfacts.syntax;

import com.sun.source.tree.AnnotatedTypeTree;
import com.sun.source.tree.AnnotationTree;
import com.sun.source.tree.ArrayTypeTree;
import com.sun.source.tree.BlockTree;
import com.sun.source.tree.IdentifierTree;
import com.sun.source.tree.MemberSelectTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ModifiersTree;
import com.sun.source.tree.ParameterizedTypeTree;
import com.sun.source.tree.ParenthesizedTree;
import com.sun.source.tree.PrimitiveTypeTree;
import com.sun.source.tree.ReturnTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TypeCastTree;
import com.sun.source.tree.TypeParameterTree;
import com.sun.source.tree.WildcardTree;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

public final class Names {
  private Names() {}

  public static String typeText(Tree type) {
    return switch (type) {
      case PrimitiveTypeTree primitive ->
          primitive.getPrimitiveTypeKind().name().toLowerCase(Locale.ROOT);
      case ParameterizedTypeTree parameterized -> typeText(parameterized.getType());
      case ArrayTypeTree array -> typeText(array.getType()) + "[]";
      case AnnotatedTypeTree annotated -> typeText(annotated.getUnderlyingType());
      default -> nameText(type);
    };
  }

  public static String writtenText(Tree type) {
    return switch (type) {
      case ParameterizedTypeTree parameterized -> parameterizedText(parameterized);
      case ArrayTypeTree array -> writtenText(array.getType()) + "[]";
      case AnnotatedTypeTree annotated -> writtenText(annotated.getUnderlyingType());
      case MemberSelectTree select ->
          writtenText(select.getExpression()) + "." + select.getIdentifier();
      case WildcardTree wildcard -> wildcardText(wildcard);
      default -> sourceText(type);
    };
  }

  private static String parameterizedText(ParameterizedTypeTree type) {
    List<String> arguments = type.getTypeArguments().stream().map(Names::writtenText).toList();
    return writtenText(type.getType()) + "<" + String.join(",", arguments) + ">";
  }

  private static String wildcardText(WildcardTree wildcard) {
    return switch (wildcard.getKind()) {
      case EXTENDS_WILDCARD -> "?extends" + writtenText(wildcard.getBound());
      case SUPER_WILDCARD -> "?super" + writtenText(wildcard.getBound());
      default -> "?";
    };
  }

  private static String nameText(Tree type) {
    return switch (type) {
      case IdentifierTree identifier -> identifier.getName().toString();
      case MemberSelectTree select -> selectText(select);
      default -> sourceText(type);
    };
  }

  private static String selectText(MemberSelectTree select) {
    List<String> segments = segments(select);
    return segments.isEmpty() ? sourceText(select) : trimPackage(segments);
  }

  private static String sourceText(Tree type) {
    return type.toString().replaceAll("\\s+", "");
  }

  private static String trimPackage(List<String> segments) {
    int from = 0;
    while (from < segments.size() - 1 && Character.isLowerCase(segments.get(from).charAt(0))) {
      from++;
    }
    return String.join(".", segments.subList(from, segments.size()));
  }

  public static boolean delegates(MethodTree method) {
    if (method.getBody() == null || method.getBody().getStatements().isEmpty()) {
      return false;
    }
    return method.getBody().getStatements().get(0).toString().startsWith("this(");
  }

  public static List<String> segments(Tree tree) {
    List<String> parts = new ArrayList<>();
    Tree current = tree;
    while (current instanceof MemberSelectTree select) {
      parts.add(select.getIdentifier().toString());
      current = rawType(select.getExpression());
    }
    if (current instanceof IdentifierTree identifier) {
      parts.add(identifier.getName().toString());
      Collections.reverse(parts);
      return parts;
    }
    return List.of();
  }

  private static Tree rawType(Tree tree) {
    Tree current = tree;
    while (current instanceof ParameterizedTypeTree || current instanceof AnnotatedTypeTree) {
      current =
          current instanceof ParameterizedTypeTree parameterized
              ? parameterized.getType()
              : ((AnnotatedTypeTree) current).getUnderlyingType();
    }
    return current;
  }

  public static Set<String> typeVars(List<? extends TypeParameterTree> declared) {
    Set<String> names = new HashSet<>();
    for (TypeParameterTree variable : declared) {
      names.add(variable.getName().toString());
    }
    return names;
  }

  public static boolean isInferred(@Nullable Tree type) {
    return type == null || "var".equals(type.toString());
  }

  public static boolean isThis(Tree tree) {
    return tree instanceof IdentifierTree identifier && identifier.getName().contentEquals("this");
  }

  public static @Nullable String returnedName(@Nullable BlockTree body) {
    if (body == null || body.getStatements().size() != 1) {
      return null;
    }
    if (!(body.getStatements().get(0) instanceof ReturnTree statement)
        || statement.getExpression() == null) {
      return null;
    }
    return ownName(unparen(statement.getExpression()));
  }

  private static @Nullable String ownName(Tree expression) {
    if (expression instanceof IdentifierTree identifier) {
      return identifier.getName().toString();
    }
    if (expression instanceof MemberSelectTree select
        && unparen(select.getExpression()) instanceof IdentifierTree base
        && base.getName().contentEquals("this")) {
      return select.getIdentifier().toString();
    }
    return null;
  }

  public static Tree unparen(Tree tree) {
    Tree current = tree;
    while (current instanceof ParenthesizedTree parenthesized) {
      current = parenthesized.getExpression();
    }
    return current;
  }

  public static Tree unwrap(Tree tree) {
    Tree current = unparen(tree);
    while (current instanceof TypeCastTree cast) {
      current = unparen(cast.getExpression());
    }
    return current;
  }

  public static String qualify(String pkg, String name) {
    return pkg.isEmpty() ? name : pkg + "." + name;
  }

  public static String capitalize(String name) {
    return Character.toUpperCase(name.charAt(0)) + name.substring(1);
  }

  public static String compact(Tree tree) {
    return tree.toString().replaceAll("\\s+", "").replace("this.", "");
  }

  public static boolean hasAnnotation(ModifiersTree modifiers, String simpleName) {
    for (AnnotationTree annotation : modifiers.getAnnotations()) {
      if (annotationName(annotation).equals(simpleName)) {
        return true;
      }
    }
    return false;
  }

  public static String annotationName(AnnotationTree annotation) {
    List<String> parts = segments(annotation.getAnnotationType());
    return parts.get(parts.size() - 1);
  }
}
