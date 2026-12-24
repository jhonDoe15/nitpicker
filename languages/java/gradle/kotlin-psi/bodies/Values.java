package nitpicker.kotlinpsi.bodies;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.flag;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import nitpicker.kotlinpsi.bodies.scopes.Places;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtDestructuringDeclaration;
import org.jetbrains.kotlin.psi.KtDestructuringDeclarationEntry;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtReturnExpression;

final class Values {
  private static final String NAME = "name";
  private static final String READS = "reads";
  private static final String SCOPE = "scope";

  private final Places places;
  private final Reads reads;
  final List<Object> literals = new ArrayList<>();
  final List<Object> locals = new ArrayList<>();
  final List<Object> nullReturns = new ArrayList<>();
  final List<Object> returnValues = new ArrayList<>();

  Values(Places places, Reads reads) {
    this.places = places;
    this.reads = reads;
  }

  void body(@Nullable KtExpression body, Frame frame) {
    if (body != null && Shapes.isNullLiteral(body)) {
      nullReturns.add(places.entry(body, frame));
    }
    accessor(body, frame);
  }

  void accessor(@Nullable KtExpression body, Frame frame) {
    if (!(body instanceof KtBlockExpression)) {
      yielded(body, frame, false);
    }
  }

  void lambda(KtLambdaExpression lambda, Frame frame) {
    KtExpression last = Shapes.lastStatement(lambda.getBodyExpression());
    if (!(last instanceof KtDeclaration)) {
      yielded(last, frame, true);
    }
  }

  void observe(PsiElement element, @Nullable Frame frame) {
    if (element instanceof KtProperty property && property.isLocal()) {
      local(property, frame);
    } else if (element instanceof KtDestructuringDeclaration declaration
        && element.getParent() instanceof KtBlockExpression) {
      destructured(declaration, frame);
    } else if (element instanceof KtReturnExpression returned) {
      returned(returned, frame);
    }
  }

  private void yielded(@Nullable KtExpression value, @Nullable Frame frame, boolean lambda) {
    List<Object> read = reads.of(value);
    if (value != null && read != null) {
      Map<String, Object> entry = places.entry(value, frame);
      entry.put("lambda", flag(lambda));
      entry.put(READS, read);
      returnValues.add(entry);
    }
  }

  private void returned(KtReturnExpression returned, @Nullable Frame frame) {
    KtExpression value = returned.getReturnedExpression();
    String label = returned.getLabelName();
    if (label != null) {
      Frame target = reads.labeled(returned, label);
      yielded(value, target == null ? frame : target, target != null);
      return;
    }
    if (Shapes.isNullLiteral(value)) {
      nullReturns.add(places.entry(returned, frame));
    }
    yielded(value, frame, false);
  }

  private void local(KtProperty local, @Nullable Frame frame) {
    KtExpression initializer = local.getInitializer();
    Integer scope = places.scopeOf(frame);
    if (Initializers.isLiteral(initializer)) {
      literals.add(m(NAME, local.getName(), SCOPE, scope));
    }
    locals.add(
        m(
            NAME,
            local.getName(),
            SCOPE,
            scope,
            "line",
            places.lineOf(local),
            "type",
            clip(local.getTypeReference()),
            "initializer",
            Initializers.callee(local),
            "alias",
            Initializers.alias(local),
            READS,
            reads.of(initializer),
            "origin",
            Initializers.origin(initializer),
            "initializerTypeArguments",
            Initializers.typeArguments(initializer)));
  }

  private void destructured(KtDestructuringDeclaration declaration, @Nullable Frame frame) {
    KtExpression initializer = declaration.getInitializer();
    int component = 0;
    for (KtDestructuringDeclarationEntry entry : declaration.getEntries()) {
      component++;
      locals.add(
          m(
              NAME,
              entry.getName(),
              SCOPE,
              places.scopeOf(frame),
              "line",
              places.lineOf(entry),
              "type",
              clip(entry.getTypeReference()),
              "initializer",
              Initializers.callee(initializer),
              "component",
              component,
              READS,
              reads.of(initializer)));
    }
  }
}
