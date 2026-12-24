package nitpicker.kotlinpsi.facts.calls;

import static nitpicker.kotlinpsi.syntax.Psi.arguments;
import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.List;
import java.util.Set;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import nitpicker.kotlinpsi.syntax.Psi;
import org.jetbrains.kotlin.com.intellij.psi.PsiElement;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtCallableReferenceExpression;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclarationWithBody;
import org.jetbrains.kotlin.psi.KtLambdaExpression;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtPropertyDelegate;

final class Lookups {
  private static final Set<String> NAMES =
      Set.of(
          "get",
          "getOrNull",
          "getAll",
          "inject",
          "injectOrNull",
          "getKoin",
          "koinInject",
          "koinViewModel",
          "getInstance",
          "getProvider",
          "getBinding",
          "getExistingBinding",
          "current",
          "select",
          "getReference",
          "getInjectableReference",
          "createInstance",
          "lookup",
          "lookupLink");

  private final FileContext context;
  private final Collected collected;

  Lookups(FileContext context, Collected collected) {
    this.context = context;
    this.collected = collected;
  }

  void call(KtCallExpression call, String name, @Nullable Frame frame) {
    if (!isLookup(name)) {
      return;
    }
    Arguments arguments = Arguments.of(call.getValueArguments());
    collected.add(
        Kind.LOOKUPS,
        m(
            "line",
            context.startLine(call),
            "name",
            name,
            "qualifier",
            clip(Psi.receiverOf(call)),
            "positional",
            arguments.positional(),
            "lambda",
            arguments.lambda(),
            "delegated",
            call.getParent() instanceof KtPropertyDelegate,
            "arguments",
            arguments(call),
            "default",
            isInDefaultValue(call),
            "reference",
            false,
            "scopes",
            Frames.scopes(frame)));
  }

  void reference(KtCallableReferenceExpression reference, @Nullable Frame frame) {
    String name = reference.getCallableReference().getReferencedName();
    if (!isLookup(name)) {
      return;
    }
    collected.add(
        Kind.LOOKUPS,
        m(
            "line",
            context.startLine(reference),
            "name",
            name,
            "qualifier",
            clip(reference.getReceiverExpression()),
            "positional",
            0,
            "lambda",
            false,
            "delegated",
            false,
            "arguments",
            List.of(),
            "default",
            false,
            "reference",
            true,
            "scopes",
            Frames.scopes(frame)));
  }

  private boolean isLookup(String name) {
    return context.hasLocators() && NAMES.contains(name);
  }

  private static boolean isInDefaultValue(KtCallExpression call) {
    PsiElement holder =
        PsiTreeUtil.getParentOfType(
            call,
            KtParameter.class,
            KtDeclarationWithBody.class,
            KtLambdaExpression.class,
            KtClassOrObject.class);
    return holder instanceof KtParameter parameter
        && parameter.hasDefaultValue()
        && PsiTreeUtil.isAncestor(parameter.getDefaultValue(), call, false);
  }
}
