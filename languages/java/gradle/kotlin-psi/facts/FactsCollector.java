package nitpicker.kotlinpsi.facts;

import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.bodies.Bodies;
import nitpicker.kotlinpsi.bodies.Reads;
import nitpicker.kotlinpsi.bodies.Throwing;
import nitpicker.kotlinpsi.catches.Catches;
import nitpicker.kotlinpsi.coroutines.CoroutineFacts;
import nitpicker.kotlinpsi.facts.lifetimes.Cleanups;
import nitpicker.kotlinpsi.facts.names.EnclosingName;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.input.ParsedSource;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtTryExpression;

public final class FactsCollector {
  private static final String HANDLER = "org.springframework.web.bind.annotation.ExceptionHandler";

  private final ParsedSource source;
  private final FileContext context;
  private final Collected collected = new Collected();
  private final Catches catches;
  private final Bodies bodies;
  private final Cleanups cleanups;
  private final ElementFacts elements;
  private final ScopeFrames scopes;
  private int frames;

  public FactsCollector(ParsedSource source, Set<String> nothing) {
    this.source = source;
    this.context = new FileContext(source);
    Throwing throwing = new Throwing(nothing, source.file());
    this.catches = new Catches(context::lineOf, throwing);
    Reads reads = new Reads(!source.test());
    this.bodies =
        new Bodies(
            new Bodies.Source(source.text(), source.test(), context.namesOf(HANDLER)),
            throwing,
            reads);
    this.cleanups = new Cleanups(context);
    this.elements = new ElementFacts(context, collected, reads);
    this.scopes = new ScopeFrames(context, collected, bodies);
  }

  public void collect() {
    walk(source.file(), null);
  }

  public Map<String, Object> result() {
    Map<String, Object> result = FileSummary.of(source, collected);
    result.putAll(bodies.result());
    result.putAll(elements.locks());
    result.putAll(cleanups.result());
    result.putAll(elements.launches());
    result.put("coroutines", new CoroutineFacts(source.file(), source.text()).collect());
    result.putAll(elements.loads());
    return result;
  }

  private void walk(PsiElement element, @Nullable Frame outer) {
    Frame inner = scopes.open(element, outer);
    if (inner == null) {
      observe(element, outer);
    } else {
      inner.data().put(Frames.ID, ++frames);
    }
    for (PsiElement child : element.getChildren()) {
      walk(child, inner == null ? outer : inner);
    }
  }

  private void observe(PsiElement element, @Nullable Frame frame) {
    bodies.observe(element, frame);
    elements.observe(element, frame);
    if (element instanceof KtTryExpression attempt) {
      cleanups.tryExpression(attempt, frame);
      collected
          .of(Kind.HANDLERS)
          .addAll(catches.completing(attempt, EnclosingName.of(frame, attempt)));
    }
  }
}
