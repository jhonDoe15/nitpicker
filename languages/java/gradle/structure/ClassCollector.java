package nitpicker.structure;

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ParameterizedTypeTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.TreeScanner;
import java.util.List;
import java.util.Locale;
import javax.lang.model.element.Modifier;

final class ClassCollector extends TreeScanner<Void, String> {
  private final SourceFile file;
  private final List<String> classes;

  ClassCollector(SourceFile file, List<String> classes) {
    this.file = file;
    this.classes = classes;
  }

  @Override
  public Void visitClass(ClassTree tree, String owner) {
    String simple = tree.getSimpleName().toString();
    if (simple.isEmpty()) {
      return super.visitClass(tree, owner);
    }
    String qualified = owner.isEmpty() ? simple : owner + "." + simple;
    classes.add(json(tree, qualified));
    for (Tree member : tree.getMembers()) {
      scan(member, qualified);
    }
    return null;
  }

  private String json(ClassTree tree, String name) {
    String kind = tree.getKind().toString().toLowerCase(Locale.ROOT).replace("_type", "");
    return "{\"file\":"
        + Json.quote(file.path())
        + ",\"name\":"
        + Json.quote(name)
        + ",\"start\":"
        + file.startLine(tree)
        + ",\"kind\":"
        + Json.quote(kind)
        + ",\"methods\":"
        + tree.getMembers().stream().filter(ClassCollector::isMethod).count()
        + ",\"fields\":"
        + tree.getMembers().stream().filter(member -> isInstanceField(tree, member)).count()
        + superclassJson(tree)
        + "}";
  }

  private static String superclassJson(ClassTree tree) {
    Tree superclass = tree.getExtendsClause();
    if (superclass == null) {
      return "";
    }
    Tree raw = superclass instanceof ParameterizedTypeTree generic ? generic.getType() : superclass;
    return ",\"extends\":" + Json.quote(raw.toString());
  }

  private static boolean isMethod(Tree member) {
    return member instanceof MethodTree method && !method.getName().contentEquals("<init>");
  }

  private static boolean isInstanceField(ClassTree owner, Tree member) {
    boolean inInterface =
        owner.getKind() == Tree.Kind.INTERFACE || owner.getKind() == Tree.Kind.ANNOTATION_TYPE;
    return !inInterface
        && member instanceof VariableTree field
        && !field.getModifiers().getFlags().contains(Modifier.STATIC);
  }
}
