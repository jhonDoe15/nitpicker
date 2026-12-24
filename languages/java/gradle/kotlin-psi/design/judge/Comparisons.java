package nitpicker.kotlinpsi.design.judge;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Objects;
import java.util.regex.Pattern;
import nitpicker.kotlinpsi.design.model.Kinds;
import nitpicker.kotlinpsi.design.model.Owner;
import nitpicker.kotlinpsi.design.model.Prop;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.design.syntax.Ps;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtBinaryExpression;
import org.jetbrains.kotlin.psi.KtCallExpression;
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.KtNameReferenceExpression;

final class Comparisons {
  private static final Pattern WHITESPACE = Pattern.compile("\\s+");

  record Subject(String id, @Nullable Owner enumOwner) {}

  record Equality(@Nullable KtExpression subject, List<String> constants) {
    String text() {
      String text = Objects.requireNonNull(Ps.strip(subject)).getText();
      return WHITESPACE.matcher(text).replaceAll("");
    }
  }

  private final Ctx ctx;
  private final Constants constants;

  Comparisons(Ctx ctx, Constants constants) {
    this.ctx = ctx;
    this.constants = constants;
  }

  @Nullable
  Equality equality(@Nullable KtExpression condition) {
    List<KtExpression> alternatives = alternatives(condition);
    Equality first = single(alternatives.get(0));
    if (first == null) {
      return null;
    }
    List<String> values = new ArrayList<>(first.constants());
    for (KtExpression alternative : alternatives.subList(1, alternatives.size())) {
      Equality next = single(alternative);
      if (next == null || !first.text().equals(next.text())) {
        return null;
      }
      values.addAll(next.constants());
    }
    return new Equality(first.subject(), values);
  }

  private static List<KtExpression> alternatives(@Nullable KtExpression condition) {
    List<KtExpression> found = new ArrayList<>();
    Deque<KtExpression> pending = new ArrayDeque<>();
    pending.push(Objects.requireNonNull(condition));
    while (!pending.isEmpty()) {
      KtExpression next = pending.pop();
      if (Ps.parens(next) instanceof KtBinaryExpression either
          && either.getOperationToken() == KtTokens.OROR) {
        pending.push(Objects.requireNonNull(either.getRight()));
        pending.push(Objects.requireNonNull(either.getLeft()));
      } else {
        found.add(next);
      }
    }
    return found;
  }

  private @Nullable Equality single(KtExpression condition) {
    KtExpression e = Ps.parens(condition);
    if (e instanceof KtBinaryExpression binary) {
      return binary(binary);
    }
    return e instanceof KtDotQualifiedExpression dot ? equalsCall(dot) : null;
  }

  private @Nullable Equality binary(KtBinaryExpression binary) {
    Object token = binary.getOperationToken();
    if (token == KtTokens.EQEQ || token == KtTokens.EQEQEQ) {
      return compare(binary.getLeft(), binary.getRight());
    }
    List<String> values =
        token == KtTokens.IN_KEYWORD ? constants.all(binary.getRight(), null) : null;
    return values == null ? null : new Equality(binary.getLeft(), values);
  }

  private @Nullable Equality equalsCall(KtDotQualifiedExpression dot) {
    if (!(dot.getSelectorExpression() instanceof KtCallExpression call)
        || !"equals".equals(Ps.name(call))
        || call.getValueArguments().size() != 1) {
      return null;
    }
    return compare(
        dot.getReceiverExpression(), call.getValueArguments().get(0).getArgumentExpression());
  }

  private @Nullable Equality compare(@Nullable KtExpression left, @Nullable KtExpression right) {
    String onLeft = constants.of(left, null);
    String onRight = constants.of(right, null);
    if (onRight != null) {
      return onLeft == null ? new Equality(left, List.of(onRight)) : null;
    }
    return onLeft == null ? null : new Equality(right, List.of(onLeft));
  }

  @Nullable
  Subject subject(@Nullable KtExpression expression) {
    KtExpression e = Ps.strip(expression);
    Owner type = ctx.typer.typeOf(e).owner;
    if (type != null && "enum".equals(Kinds.of(type))) {
      return new Subject(type.id(), type);
    }
    Prop prop = fieldOf(e);
    return prop != null && prop.field ? new Subject(prop.owner.id() + "." + prop.name, null) : null;
  }

  private @Nullable Prop fieldOf(@Nullable KtExpression e) {
    if (e instanceof KtNameReferenceExpression name) {
      return ctx.bindings.bind(name).field();
    }
    if (e instanceof KtDotQualifiedExpression dot
        && dot.getSelectorExpression() instanceof KtNameReferenceExpression selector) {
      Owner receiver = ctx.typer.typeOf(dot.getReceiverExpression()).owner;
      return receiver == null ? null : ctx.members.prop(receiver, selector.getReferencedName());
    }
    return null;
  }
}
