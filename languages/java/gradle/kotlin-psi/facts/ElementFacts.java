package nitpicker.kotlinpsi.facts;

import java.util.LinkedHashMap;
import java.util.Map;
import nitpicker.kotlinpsi.bodies.Initializers;
import nitpicker.kotlinpsi.bodies.Reads;
import nitpicker.kotlinpsi.facts.calls.Calls;
import nitpicker.kotlinpsi.facts.declare.DeclaredTypes;
import nitpicker.kotlinpsi.facts.declare.Properties;
import nitpicker.kotlinpsi.facts.launches.UseLaunches;
import nitpicker.kotlinpsi.facts.locking.Locking;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.updates.Updates;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.timeouts.Timeouts;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtConstructorDelegationCall;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtTypeAlias;
import org.jetbrains.kotlin.psi.KtUnaryExpression;

final class ElementFacts {
  private final Properties properties;
  private final DeclaredTypes types;
  private final Calls calls;
  private final Timeouts timeouts;
  private final Locking locking;
  private final Updates updates;
  private final UseLaunches launches;
  private final @Nullable ProductionFacts production;

  ElementFacts(FileContext context, Collected collected, Reads reads) {
    this.properties = new Properties(context, collected, reads);
    this.types = new DeclaredTypes(context, collected);
    this.calls = new Calls(context, collected);
    this.timeouts = new Timeouts(context.file(), context.text(), collected.of(Kind.TIMEOUTS));
    this.locking = new Locking(context);
    this.updates = new Updates(context, collected);
    this.launches = new UseLaunches(context);
    this.production = ProductionFacts.of(context, collected);
  }

  void observe(PsiElement element, @Nullable Frame frame) {
    declaration(element, frame);
    invocation(element, frame);
    if (element instanceof KtBinaryExpression binary) {
      locking.assignment(binary, frame);
      updates.assignment(binary, frame);
    } else if (element instanceof KtUnaryExpression unary) {
      locking.step(unary, frame);
    }
    if (production != null) {
      production.observe(element, frame);
    }
  }

  Map<String, Object> locks() {
    return locking.result();
  }

  Map<String, Object> launches() {
    return launches.result();
  }

  Map<String, Object> loads() {
    return production == null ? new LinkedHashMap<>() : production.result();
  }

  private void declaration(PsiElement element, @Nullable Frame frame) {
    if (element instanceof KtProperty property) {
      KtExpression initializer = property.getInitializer();
      types.declare(
          property, initializer == null ? Initializers.lazyValue(property) : initializer, frame);
      properties.declare(property, frame);
    } else if (element instanceof KtParameter parameter) {
      types.declare(parameter, null, frame);
    } else if (element instanceof KtTypeAlias alias) {
      types.alias(alias);
    }
  }

  private void invocation(PsiElement element, @Nullable Frame frame) {
    if (element instanceof KtCallExpression call) {
      launches.call(call, frame);
      calls.call(call, frame);
      timeouts.call(call, frame);
      locking.call(call, frame);
    } else if (element instanceof KtCallableReferenceExpression reference) {
      locking.reference(reference, frame);
      calls.reference(reference, frame);
    } else if (element instanceof KtConstructorDelegationCall delegation) {
      calls.constructor(delegation, frame);
    }
  }
}
