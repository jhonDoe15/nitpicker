package nitpicker.structure;

import com.sun.source.tree.BlockTree;
import com.sun.source.tree.ClassTree;
import com.sun.source.tree.ExpressionTree;
import com.sun.source.tree.LambdaExpressionTree;
import com.sun.source.tree.MethodInvocationTree;
import com.sun.source.tree.MethodTree;
import com.sun.source.tree.ParenthesizedTree;
import com.sun.source.tree.Tree;
import com.sun.source.tree.TypeCastTree;
import com.sun.source.tree.TypeParameterTree;
import com.sun.source.tree.VariableTree;
import com.sun.source.util.TreeScanner;
import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.Set;
import javax.lang.model.element.Modifier;
import nitpicker.structure.measure.ListCallbacks;
import nitpicker.structure.measure.Measure;
import nitpicker.structure.signature.DerivedQuery;

final class UnitCollector extends TreeScanner<Void, String> {
  private static final String INITIALIZER = "\"initializer\":true";
  private static final String DERIVED_QUERY = ",\"derivedQuery\":true";

  private final SourceFile file;
  private final List<String> entries;
  private final Deque<List<? extends TypeParameterTree>> typeScopes = new ArrayDeque<>();
  private final Deque<ClassTree> owners = new ArrayDeque<>();
  private final Set<LambdaExpressionTree> listCallbacks = new HashSet<>();

  UnitCollector(SourceFile file, List<String> entries) {
    this.file = file;
    this.entries = entries;
  }

  @Override
  public Void visitClass(ClassTree tree, String owner) {
    String simple = tree.getSimpleName().toString();
    String name = simple.isEmpty() ? "<anonymous>" : simple;
    String qualified = owner.isEmpty() ? name : owner + "." + name;
    typeScopes.push(tree.getTypeParameters());
    owners.push(tree);
    for (Tree member : tree.getMembers()) {
      scan(member, qualified);
    }
    owners.pop();
    typeScopes.pop();
    return null;
  }

  @Override
  public Void visitMethod(MethodTree tree, String owner) {
    if (tree.getModifiers().getFlags().contains(Modifier.NATIVE)
        || owners.element().getKind() == Tree.Kind.ANNOTATION_TYPE) {
      return null;
    }
    String scope = owner + "." + MethodFacts.name(tree, owner);
    BlockTree body = tree.getBody();
    typeScopes.push(tree.getTypeParameters());
    add(
        tree,
        new Unit(
            scope,
            MethodFacts.signature(scope, tree),
            body == null ? Measure.NOTHING : Measure.ofBlock(body),
            tree.getParameters().size(),
            MethodFacts.json(tree, typeVariables(), file.unit())
                + (DerivedQuery.isDerived(tree, owners.element()) ? DERIVED_QUERY : "")));
    if (body != null) {
      nested(body, owner, scope);
    }
    typeScopes.pop();
    return null;
  }

  @Override
  public Void visitVariable(VariableTree tree, String owner) {
    ExpressionTree initializer = tree.getInitializer();
    if (initializer == null) {
      return null;
    }
    String scope = owner + "." + tree.getName();
    Optional<LambdaExpressionTree> lambda = lambdaOf(initializer);
    if (lambda.isPresent()) {
      addLambda(lambda.get(), owner, scope);
      return null;
    }
    Measure measure = Measure.ofExpression(initializer);
    if (measure.branches() > 0 || measure.maxNesting() > 0) {
      add(tree, new Unit(scope, scope, measure, 0, INITIALIZER));
    }
    nested(initializer, owner, scope);
    return null;
  }

  @Override
  public Void visitBlock(BlockTree tree, String owner) {
    String scope = owner + (tree.isStatic() ? ".<clinit>" : ".<init>");
    if (!tree.getStatements().isEmpty()) {
      add(tree, new Unit(scope, scope, Measure.ofBlock(tree), 0, INITIALIZER));
    }
    nested(tree, owner, scope);
    return null;
  }

  private void addLambda(LambdaExpressionTree lambda, String owner, String scope) {
    Tree body = lambda.getBody();
    Measure measure =
        body instanceof BlockTree ? Measure.ofBlock(body) : Measure.ofExpression(body);
    Measure judged = listCallbacks.contains(lambda) ? measure.judgedInItsMethod() : measure;
    add(lambda, new Unit(scope, scope, judged, lambda.getParameters().size(), "\"lambda\":true"));
    nested(body, owner, scope);
  }

  private void nested(Tree root, String owner, String scope) {
    new TreeScanner<Void, String>() {
      @Override
      public Void visitMethodInvocation(MethodInvocationTree call, String parent) {
        listCallbacks.addAll(ListCallbacks.of(call));
        return super.visitMethodInvocation(call, parent);
      }

      @Override
      public Void visitClass(ClassTree inner, String parent) {
        return UnitCollector.this.visitClass(inner, owner);
      }

      @Override
      public Void visitLambdaExpression(LambdaExpressionTree lambda, String parent) {
        addLambda(lambda, owner, parent + ".<lambda>");
        return null;
      }

      @Override
      public Void visitVariable(VariableTree variable, String parent) {
        Optional<LambdaExpressionTree> lambda =
            Optional.ofNullable(variable.getInitializer()).flatMap(UnitCollector::lambdaOf);
        if (lambda.isEmpty()) {
          return super.visitVariable(variable, parent);
        }
        addLambda(lambda.get(), owner, parent + "." + variable.getName());
        return null;
      }
    }.scan(root, scope);
  }

  private Map<String, TypeParameterTree> typeVariables() {
    Map<String, TypeParameterTree> variables = new HashMap<>();
    typeScopes
        .descendingIterator()
        .forEachRemaining(
            scope ->
                scope.forEach(
                    parameter -> variables.put(parameter.getName().toString(), parameter)));
    return variables;
  }

  private void add(Tree node, Unit unit) {
    long start = file.startLine(node);
    long end = file.endLine(node);
    entries.add(
        "{\"file\":"
            + Json.quote(file.path())
            + ",\"name\":"
            + Json.quote(unit.name())
            + ",\"start\":"
            + start
            + ",\"end\":"
            + end
            + ",\"lines\":"
            + (end - start + 1)
            + ",\"statements\":"
            + unit.measure().statements()
            + ",\"maxControlNesting\":"
            + unit.measure().maxNesting()
            + ",\"parameters\":"
            + unit.parameters()
            + ",\"complexity\":"
            + (1 + unit.measure().branches())
            + ",\"signature\":"
            + Json.quote(unit.signature())
            + ","
            + unit.extra()
            + "}");
  }

  private static Optional<LambdaExpressionTree> lambdaOf(ExpressionTree expression) {
    Tree value = expression;
    while (value instanceof ParenthesizedTree || value instanceof TypeCastTree) {
      value =
          value instanceof TypeCastTree cast
              ? cast.getExpression()
              : ((ParenthesizedTree) value).getExpression();
    }
    return value instanceof LambdaExpressionTree lambda ? Optional.of(lambda) : Optional.empty();
  }

  private record Unit(
      String name, String signature, Measure measure, int parameters, String extra) {}
}
