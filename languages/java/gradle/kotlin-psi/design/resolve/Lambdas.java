package nitpicker.kotlinpsi.design.resolve;

import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Shapes;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtFunctionLiteral;
import org.jetbrains.kotlin.psi.KtFunctionType;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtProperty;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.KtValueArgument;

public final class Lambdas {
  private static final Set<String> PLAIN =
      Set.of(
          "let",
          "also",
          "takeIf",
          "takeUnless",
          "repeat",
          "map",
          "mapNotNull",
          "mapIndexed",
          "flatMap",
          "filter",
          "filterNot",
          "filterIsInstance",
          "forEach",
          "forEachIndexed",
          "onEach",
          "any",
          "all",
          "none",
          "count",
          "sumOf",
          "sortedBy",
          "sortedByDescending",
          "sortBy",
          "minByOrNull",
          "maxByOrNull",
          "find",
          "firstOrNull",
          "first",
          "last",
          "lastOrNull",
          "indexOfFirst",
          "indexOfLast",
          "groupBy",
          "associate",
          "associateBy",
          "associateWith",
          "fold",
          "reduce",
          "partition",
          "takeWhile",
          "dropWhile",
          "getOrPut",
          "getOrElse",
          "use",
          "synchronized",
          "withLock",
          "measureTimeMillis",
          "measureNanoTime",
          "mapValues",
          "mapKeys",
          "removeIf",
          "sumBy",
          "distinctBy",
          "zip",
          "runningFold",
          "scan");
  private static final Set<String> RECEIVER =
      Set.of(
          "run",
          "apply",
          "with",
          "buildString",
          "buildList",
          "buildMap",
          "buildSet",
          "runCatching");
  private static final Set<String> VALUE = Set.of("use", "let", "also", "takeIf", "takeUnless");
  private static final Set<String> ELEMENTS =
      Set.of(
          "forEach",
          "onEach",
          "map",
          "mapNotNull",
          "flatMap",
          "filter",
          "filterNot",
          "any",
          "all",
          "none",
          "count",
          "find",
          "first",
          "firstOrNull",
          "last",
          "lastOrNull",
          "sumOf",
          "groupBy",
          "associateBy",
          "associateWith",
          "partition",
          "takeWhile",
          "dropWhile",
          "removeIf",
          "distinctBy",
          "minByOrNull",
          "maxByOrNull",
          "sortedBy",
          "sortedByDescending",
          "sortBy",
          "indexOfFirst",
          "indexOfLast");
  private static final Set<String> NO_RECEIVER_ESCAPING =
      Set.of(
          "lazy",
          "computeIfAbsent",
          "computeIfPresent",
          "compute",
          "merge",
          "replaceAll",
          "thenBy",
          "compareBy",
          "Comparator",
          "Runnable",
          "Callable");

  private final Ctx ctx;

  Lambdas(Ctx ctx) {
    this.ctx = ctx;
  }

  private static String hostName(KtLambdaExpression lambda) {
    KtCallExpression host = Shapes.hostOf(lambda);
    return host == null ? "" : String.valueOf(Ps.name(host));
  }

  public @Nullable KtExpression valueReceiver(PsiElement literal) {
    return hostReceiver(literal, VALUE);
  }

  @Nullable
  KtExpression elementsOf(PsiElement literal) {
    return hostReceiver(literal, ELEMENTS);
  }

  private static @Nullable KtExpression hostReceiver(PsiElement literal, Set<String> hosts) {
    if (!(literal instanceof KtFunctionLiteral function)
        || function.getValueParameters().size() > 1) {
      return null;
    }
    KtCallExpression host = Shapes.hostOf((KtLambdaExpression) function.getParent());
    return host != null && hosts.contains(String.valueOf(Ps.name(host)))
        ? Ps.receiverOf(host)
        : null;
  }

  static @Nullable KtExpression implicitReceiver(KtLambdaExpression lambda) {
    KtCallExpression host = Shapes.hostOf(lambda);
    if (host == null) {
      return null;
    }
    String name = String.valueOf(Ps.name(host));
    return switch (name) {
      case "apply", "run" -> Ps.receiverOf(host);
      case "with" -> host.getValueArguments().get(0).getArgumentExpression();
      default -> null;
    };
  }

  public boolean transparent(KtLambdaExpression lambda) {
    String name = hostName(lambda);
    return PLAIN.contains(name) || RECEIVER.contains(name);
  }

  public boolean receiver(KtLambdaExpression lambda) {
    KtCallExpression host = Shapes.hostOf(lambda);
    if (host == null) {
      return lambda.getParent() instanceof KtProperty property
          && property.getTypeReference() != null
          && property.getTypeReference().getTypeElement() instanceof KtFunctionType type
          && type.getReceiverTypeReference() != null;
    }
    String name = String.valueOf(Ps.name(host));
    if (PLAIN.contains(name) || NO_RECEIVER_ESCAPING.contains(name)) {
      return false;
    }
    Fun target = RECEIVER.contains(name) ? null : ctx.calls.target(host);
    KtParameter parameter = target == null ? null : parameterFor(lambda, host, target);
    return parameter == null || takesReceiver(parameter.getTypeReference(), true);
  }

  private static boolean takesReceiver(@Nullable KtTypeReference declared, boolean otherwise) {
    if (declared != null && Ps.typeElement(declared) instanceof KtFunctionType function) {
      return function.getReceiverTypeReference() != null;
    }
    return otherwise;
  }

  private static @Nullable KtParameter parameterFor(
      KtLambdaExpression lambda, KtCallExpression host, Fun target) {
    List<KtParameter> params = target.params;
    int index = params.size() - 1;
    List<KtValueArgument> arguments = host.getValueArguments();
    for (int i = 0; i < arguments.size(); i++) {
      KtValueArgument argument = arguments.get(i);
      if (argument.getArgumentExpression() == lambda && !(argument instanceof KtLambdaArgument)) {
        index = i;
      }
    }
    return index < params.size() ? params.get(index) : null;
  }
}
