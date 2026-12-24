package nitpicker.kotlinpsi.facts.calls;

import static nitpicker.kotlinpsi.syntax.Psi.arguments;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.facts.tree.Invocations;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.name.Name;
import org.jetbrains.kotlin.psi.KtBlockExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.ValueArgument;
import org.jetbrains.kotlin.resolve.ImportPath;

final class Waits {
  private static final Set<String> NAMES =
      Set.of(
          "sleep",
          "parkNanos",
          "wait",
          "join",
          "delay",
          "continually",
          "after",
          "waitForTimeout",
          "until",
          "pollDelay",
          "during");

  private final FileContext context;
  private final Collected collected;
  private final Map<String, Import> imports;

  private record Import(String path, String name) {}

  Waits(FileContext context, Collected collected) {
    this.context = context;
    this.collected = collected;
    this.imports = importsOf(context.file());
  }

  void call(KtCallExpression call, String written, @Nullable Frame frame) {
    Import imported = imports.get(written);
    String name = imported == null ? written : imported.name();
    if (!(context.isTest() && NAMES.contains(name))) {
      return;
    }
    PsiElement whole = Invocations.withReceiver(call);
    String qualifier = clip(Psi.receiverOf(call));
    String path = imported == null || qualifier != null ? null : imported.path();
    collected.add(
        Kind.WAITS,
        m(
            "line",
            context.startLine(whole),
            "name",
            name,
            "qualifier",
            qualifier,
            "imported",
            path,
            "arguments",
            arguments(call),
            "lambda",
            lambdaText(call),
            "statement",
            whole.getParent() instanceof KtBlockExpression,
            "outer",
            callOn(whole),
            "scopes",
            Frames.scopes(frame)));
  }

  private static Map<String, Import> importsOf(KtFile file) {
    Map<String, Import> imports = new HashMap<>();
    for (KtImportDirective directive : file.getImportDirectives()) {
      ImportPath path = directive.getImportPath();
      Name imported = path.getImportedName();
      String name = path.getFqName().shortName().asString();
      if (imported != null && NAMES.contains(name)) {
        imports.put(imported.asString(), new Import(path.getFqName().asString(), name));
      }
    }
    return imports;
  }

  private static @Nullable Map<String, Object> callOn(PsiElement receiver) {
    return receiver.getParent() instanceof KtDotQualifiedExpression parent
            && parent.getSelectorExpression() instanceof KtCallExpression next
        ? m("name", Invocations.calleeName(next), "arguments", arguments(next))
        : null;
  }

  private static @Nullable String lambdaText(KtCallExpression call) {
    String text = null;
    for (ValueArgument argument : call.getValueArguments()) {
      if (argument.getArgumentExpression() instanceof KtLambdaExpression lambda) {
        text = clip(lambda.getBodyExpression());
      }
    }
    return text;
  }
}
