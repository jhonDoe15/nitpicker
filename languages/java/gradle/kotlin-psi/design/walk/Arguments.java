package nitpicker.kotlinpsi.design.walk;

import java.util.List;
import java.util.Objects;
import java.util.function.Consumer;
import nitpicker.kotlinpsi.design.collect.Uses;
import nitpicker.kotlinpsi.design.lookup.Arity;
import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtExpression;
import org.jetbrains.kotlin.psi.ValueArgument;

final class Arguments {
  private final Scope scope;
  private final Uses uses;
  private final Consumer<KtExpression> visitor;

  Arguments(Scope scope, Uses uses, Consumer<KtExpression> visitor) {
    this.scope = scope;
    this.uses = uses;
    this.visitor = visitor;
  }

  void forward(List<? extends ValueArgument> arguments, @Nullable Fun target) {
    List<Arity.Arg> args = Arity.args(arguments);
    List<Integer> mapping = target == null ? List.of() : positions(target, args);
    for (int i = 0; i < args.size(); i++) {
      KtExpression expression = args.get(i).expression();
      Uses.Use use = uses.of(scope.parameterOf(expression));
      if (use == null) {
        visitor.accept(expression);
      } else if (target == null
          || scope.escapes(expression)
          || arguments.get(i).getSpreadElement() != null) {
        use.hide();
      } else {
        use.forward(target, mapping.get(i));
      }
    }
  }

  private static List<Integer> positions(Fun target, List<Arity.Arg> args) {
    return Objects.requireNonNull(Arity.bind(target.params, args));
  }
}
