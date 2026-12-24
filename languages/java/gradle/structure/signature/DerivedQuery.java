package nitpicker.structure.signature;

import com.sun.source.tree.ClassTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ParameterizedTypeTree;
import com.sun.source.tree.Tree;
import java.util.regex.Pattern;

public final class DerivedQuery {
  private static final Pattern NAME =
      Pattern.compile(
          "(?:find|read|get|query|search|stream|count|exists|delete|remove)"
              + "(?:[A-Z0-9]\\w*)?By[A-Z]\\w*");
  private static final Pattern WRITTEN_QUERY = Pattern.compile("(?:.*\\.)?(?:Native)?Query");
  private static final Pattern REPOSITORY = Pattern.compile(".*(?:Repository|Repo|Dao|DAO)");

  private DerivedQuery() {}

  public static boolean isDerived(MethodTree tree, ClassTree owner) {
    return tree.getBody() == null
        && owner.getKind() == Tree.Kind.INTERFACE
        && NAME.matcher(tree.getName()).matches()
        && owner.getImplementsClause().stream().anyMatch(DerivedQuery::isRepository)
        && tree.getModifiers().getAnnotations().stream()
            .map(annotation -> annotation.getAnnotationType().toString())
            .noneMatch(name -> WRITTEN_QUERY.matcher(name).matches());
  }

  private static boolean isRepository(Tree type) {
    Tree erased =
        type instanceof ParameterizedTypeTree parameterized ? parameterized.getType() : type;
    return REPOSITORY.matcher(erased.toString()).matches();
  }
}
