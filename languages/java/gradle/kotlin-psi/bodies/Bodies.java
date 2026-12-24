package nitpicker.kotlinpsi.bodies;

import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import nitpicker.kotlinpsi.bodies.calls.Iterables;
import nitpicker.kotlinpsi.bodies.scopes.ExceptionUses;
import nitpicker.kotlinpsi.bodies.scopes.NullTests;
import nitpicker.kotlinpsi.bodies.scopes.Places;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtArrayAccessExpression;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtCatchClause;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtForExpression;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtPropertyAccessor;
import org.jetbrains.kotlin.psi.KtThrowExpression;

public final class Bodies {
  public record Source(String text, boolean test, Set<String> handlerNames) {}

  private static final String READS = "reads";

  private final Source source;
  private final Throwing throwing;
  private final Reads reads;
  private final Places places;
  private final Invocations invocations;
  private final Values values;
  private final NullTests nullTests;
  private final ExceptionUses exceptionUses;
  private final List<Object> catches = new ArrayList<>();
  private final List<Object> throwsList = new ArrayList<>();

  public Bodies(Source source, Throwing throwing, Reads reads) {
    this.source = source;
    this.throwing = throwing;
    this.reads = reads;
    this.places = new Places(source.text());
    this.invocations = new Invocations(places, reads, throwing);
    this.values = new Values(places, reads);
    this.nullTests = new NullTests(places);
    this.exceptionUses = new ExceptionUses(places);
  }

  public void function(Frame inner, KtNamedFunction function) {
    if (source.test()) {
      return;
    }
    KtExpression body = function.getBodyExpression();
    Map<String, Object> detail = m("line", places.lineAt(function.getTextOffset()));
    if (body != null && isHashCode(function)) {
      detail.put(READS, namesIn(body));
    }
    places.describe(inner, detail);
    values.body(body, inner);
    if (body != null
        && annotationNames(function).stream().anyMatch(source.handlerNames()::contains)) {
      exceptionUses.collect(function, inner);
    }
  }

  private static boolean isHashCode(KtNamedFunction function) {
    return "hashCode".equals(function.getName()) && function.getValueParameters().isEmpty();
  }

  private static List<Object> namesIn(KtExpression body) {
    Collection<KtNameReferenceExpression> names =
        PsiTreeUtil.collectElementsOfType(body, KtNameReferenceExpression.class);
    Set<String> sorted = new TreeSet<>();
    for (KtNameReferenceExpression name : names) {
      sorted.add(name.getReferencedName());
    }
    return new ArrayList<>(sorted);
  }

  public void lambda(KtLambdaExpression lambda, Frame inner) {
    reads.enter(lambda, inner);
    if (!source.test()) {
      places.describe(inner, m(READS, reads.of(Reads.sourceOf(lambda))));
      values.lambda(lambda, inner);
    }
  }

  public void loop(KtForExpression loop, Frame inner) {
    if (!source.test()) {
      places.describe(inner, m(READS, reads.of(loop.getLoopRange())));
    }
  }

  public void accessor(KtPropertyAccessor accessor, Frame inner) {
    if (!source.test()) {
      values.accessor(accessor.getBodyExpression(), inner);
    }
  }

  public void iterable(Frame inner, PsiElement element) {
    if (source.test()) {
      return;
    }
    Map<String, Object> detail = m("line", places.lineOf(element));
    KtExpression collection = Iterables.sourceOf(element);
    if (collection != null) {
      detail.put("collection", Iterables.describe(collection));
    }
    places.describe(inner, detail);
  }

  public void observe(PsiElement element, @Nullable Frame frame) {
    if (source.test()) {
      return;
    }
    if (element instanceof KtCallExpression call) {
      invocations.call(call, frame);
    } else if (element instanceof KtArrayAccessExpression access) {
      invocations.read(access, frame);
    } else if (element instanceof KtCallableReferenceExpression reference) {
      invocations.reference(reference, frame);
    } else if (element instanceof KtBinaryExpression binary) {
      invocations.assignment(binary, frame);
      nullTests.binary(binary, frame);
    } else if (element instanceof KtCatchClause clause) {
      catchClause(clause, frame);
    } else if (element instanceof KtThrowExpression expression) {
      thrown(expression, frame);
    } else {
      values.observe(element, frame);
    }
  }

  private void thrown(KtThrowExpression expression, @Nullable Frame frame) {
    Map<String, Object> thrown = Throwing.thrown(expression);
    if (thrown != null) {
      Map<String, Object> entry = places.entry(expression, frame);
      entry.putAll(thrown);
      throwsList.add(entry);
    }
  }

  private void catchClause(KtCatchClause clause, @Nullable Frame frame) {
    KtParameter parameter = clause.getCatchParameter();
    Map<String, Object> entry = places.entry(clause, frame);
    entry.put("name", parameter.getName());
    entry.put("type", clip(parameter.getTypeReference()));
    entry.put("throws", throwing.throwsIn(clause.getCatchBody()));
    catches.add(entry);
  }

  public Map<String, Object> result() {
    if (source.test()) {
      return Map.of();
    }
    reads.resolve(places::scopeOf);
    return m(
        "scopes",
        places.scopes(),
        "invocations",
        invocations.entries(),
        "catches",
        catches,
        "literals",
        values.literals,
        "nullReturns",
        values.nullReturns,
        "returnValues",
        values.returnValues,
        "exceptionUses",
        exceptionUses.uses(),
        "locals",
        values.locals,
        "throws",
        throwsList,
        "nullTests",
        nullTests.tests());
  }
}
