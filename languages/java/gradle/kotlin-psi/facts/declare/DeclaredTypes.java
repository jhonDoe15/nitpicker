package nitpicker.kotlinpsi.facts.declare;

import static nitpicker.kotlinpsi.syntax.Psi.clip;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.withoutTypeArguments;

import java.util.regex.Matcher;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtCallableDeclaration;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtTypeAlias;
import org.jetbrains.kotlin.psi.KtTypeReference;

public final class DeclaredTypes {
  private static final Pattern CALL_ROOT = Pattern.compile("^\\s*([\\w.]+)\\s*\\(");
  private static final int TYPE_LIMIT = 120;
  private static final int TARGET_LIMIT = 200;

  private final FileContext context;
  private final Collected collected;

  public DeclaredTypes(FileContext context, Collected collected) {
    this.context = context;
    this.collected = collected;
  }

  public void declare(
      KtCallableDeclaration declaration,
      @Nullable KtExpression initializer,
      @Nullable Frame frame) {
    if (!context.hasLocators() || declaration.getName() == null) {
      return;
    }
    String type = typeOf(declaration.getTypeReference(), initializer);
    if (type != null) {
      Object kind = frame == null ? null : frame.kind();
      collected.add(
          Kind.TYPED,
          m(
              "name",
              declaration.getName(),
              "type",
              clip(type, TYPE_LIMIT),
              "scope",
              Frames.valueOf(frame, Frames.ID),
              "member",
              Frames.CLASS.equals(kind) || Frames.OBJECT.equals(kind)));
    }
  }

  public void alias(KtTypeAlias alias) {
    String target = withoutTypeArguments(alias.getTypeReference().getText());
    collected.add(
        Kind.TYPE_ALIASES, m("name", alias.getName(), "target", clip(target, TARGET_LIMIT)));
  }

  private static @Nullable String typeOf(
      @Nullable KtTypeReference declared, @Nullable KtExpression initializer) {
    if (declared != null) {
      return withoutTypeArguments(declared.getText()).replace("?", "").trim();
    }
    if (initializer == null) {
      return null;
    }
    Matcher call = CALL_ROOT.matcher(initializer.getText());
    return call.find() ? call.group(1) : null;
  }
}
