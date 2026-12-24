package nitpicker.kotlinpsi.timeouts;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.isNamed;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.nameOf;
import static nitpicker.kotlinpsi.syntax.Psi.receiverOf;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.descendants;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.enclosingBody;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.localProperty;
import static nitpicker.kotlinpsi.timeouts.TimeoutTrees.stops;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Lines;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.name.Name;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtQualifiedExpression;
import org.jetbrains.kotlin.psi.KtValueArgument;
import org.jetbrains.kotlin.resolve.ImportPath;

public final class Timeouts {
  private static final Set<String> BLOCKS = Set.of("withTimeout", "withTimeoutOrNull");
  private static final Set<String> FUTURE_TIMEOUTS = Set.of("orTimeout", "completeOnTimeout");
  private static final Set<String> WAITS = Set.of("await", "join");
  private static final Set<String> GROUP_WAITS = Set.of("awaitAll", "joinAll");
  private static final Set<String> COLLECTIONS =
      Set.of("listOf", "setOf", "arrayOf", "mutableListOf");

  private final List<Object> sink;
  private final Lines lines;
  private final Map<String, String> blocks = new HashMap<>();

  public Timeouts(KtFile file, String text, List<Object> sink) {
    this.sink = sink;
    this.lines = new Lines(text);
    BLOCKS.forEach(name -> blocks.put(name, name));
    for (KtImportDirective directive : file.getImportDirectives()) {
      addAlias(directive.getImportPath());
    }
  }

  private void addAlias(ImportPath path) {
    Name alias = path.getAlias();
    String imported = path.getFqName().shortName().asString();
    if (alias != null && BLOCKS.contains(imported)) {
      blocks.put(alias.asString(), imported);
    }
  }

  public void call(KtCallExpression call, @Nullable Frame frame) {
    String name = nameOf(call.getCalleeExpression());
    if (name == null) {
      return;
    }
    String block = blocks.get(name);
    KtExpression receiver = receiverOf(call);
    if (block != null) {
      add(call, frame, block(call, name, block));
    } else if (receiver != null) {
      add(call.getParent(), frame, future(call, receiver, name));
    }
  }

  private void add(PsiElement at, @Nullable Frame frame, @Nullable Map<String, Object> entry) {
    if (entry != null) {
      int line = lines.index(at.getTextRange().getStartOffset()) + 1;
      Map<String, Object> located =
          m(
              "line", line,
              "owner", enclosing(frame, "class", "qualified"),
              "function", enclosing(frame, "fun", "name"));
      located.putAll(entry);
      sink.add(located);
    }
  }

  private static String enclosing(@Nullable Frame frame, String kind, String key) {
    Frame nearest = frame == null ? null : frame.nearest(kind);
    return nearest == null ? "" : String.valueOf(nearest.data().get(key));
  }

  private static @Nullable Map<String, Object> future(
      KtCallExpression call, KtExpression receiver, String name) {
    if (FUTURE_TIMEOUTS.contains(name)) {
      return FutureWaits.futureTimeout(call, receiver, name);
    }
    return "get".equals(name) && call.getValueArguments().size() == 2
        ? FutureWaits.get(call, receiver)
        : null;
  }

  private static @Nullable Map<String, Object> block(
      KtCallExpression call, String written, String canonical) {
    KtLambdaExpression lambda = lambdaOf(call);
    if (lambda == null) {
      return null;
    }
    List<Object> awaited = new ArrayList<>();
    Set<String> seen = new LinkedHashSet<>();
    for (String name : waitedNames(lambda)) {
      KtProperty declared = localProperty(name, call);
      if (declared != null && seen.add(name)) {
        awaited.add(startedBy(name, declared));
      }
    }
    return awaited.isEmpty()
        ? null
        : m(
            "kind",
            canonical,
            "name",
            written,
            "awaited",
            awaited,
            "stops",
            stops(enclosingBody(call)));
  }

  private static @Nullable KtLambdaExpression lambdaOf(KtCallExpression call) {
    List<KtLambdaArgument> trailing = call.getLambdaArguments();
    if (!trailing.isEmpty()) {
      return trailing.get(0).getLambdaExpression();
    }
    for (KtValueArgument argument : call.getValueArguments()) {
      if (argument.getArgumentExpression() instanceof KtLambdaExpression lambda) {
        return lambda;
      }
    }
    return null;
  }

  private static List<String> waitedNames(KtLambdaExpression lambda) {
    List<String> names = new ArrayList<>();
    for (PsiElement element : descendants(lambda, true)) {
      if (!(element instanceof KtCallExpression call)) {
        continue;
      }
      KtExpression callee = call.getCalleeExpression();
      KtExpression receiver = receiverOf(call);
      if (isNamed(callee, WAITS) && receiver instanceof KtNameReferenceExpression reference) {
        names.add(reference.getReferencedName());
      } else if (isNamed(callee, GROUP_WAITS)) {
        names.addAll(argumentNames(receiver == null ? call : collectionOf(receiver)));
      }
    }
    return names;
  }

  private static @Nullable KtCallExpression collectionOf(KtExpression receiver) {
    return receiver instanceof KtCallExpression call
            && isNamed(call.getCalleeExpression(), COLLECTIONS)
        ? call
        : null;
  }

  private static List<String> argumentNames(@Nullable KtCallExpression call) {
    List<String> names = new ArrayList<>();
    for (KtValueArgument argument :
        call == null ? List.<KtValueArgument>of() : call.getValueArguments()) {
      if (argument.getArgumentExpression() instanceof KtNameReferenceExpression reference) {
        names.add(reference.getReferencedName());
      }
    }
    return names;
  }

  private static Map<String, Object> startedBy(String name, KtProperty declared) {
    KtExpression initializer = declared.getInitializer();
    String scope = null;
    String starter = null;
    if (initializer instanceof KtQualifiedExpression qualified
        && qualified.getSelectorExpression() instanceof KtCallExpression selector) {
      scope = clip(qualified.getReceiverExpression());
      starter = nameOf(selector.getCalleeExpression());
    } else if (initializer instanceof KtCallExpression direct) {
      starter = nameOf(direct.getCalleeExpression());
    }
    return m("name", name, "scope", scope, "starter", starter);
  }
}
