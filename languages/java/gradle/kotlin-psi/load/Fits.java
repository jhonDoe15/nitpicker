package nitpicker.kotlinpsi.load;

import static nitpicker.kotlinpsi.syntax.Psi.withoutTypeArguments;

import java.util.List;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtParameter;
import org.jetbrains.kotlin.psi.KtTypeReference;
import org.jetbrains.kotlin.psi.ValueArgument;

final class Fits {
  private Fits() {}

  static boolean fits(List<? extends ValueArgument> arguments, List<KtParameter> parameters) {
    boolean varargs = parameters.stream().anyMatch(KtParameter::isVarArg);
    long required =
        parameters.stream()
            .filter(parameter -> !(parameter.hasDefaultValue() || parameter.isVarArg()))
            .count();
    return arguments.size() >= required
        && (varargs || arguments.size() <= parameters.size())
        && arguments.stream().allMatch(argument -> isKnown(argument, parameters))
        && typesFit(arguments, parameters);
  }

  private static boolean isKnown(ValueArgument argument, List<KtParameter> parameters) {
    if (!argument.isNamed()) {
      return true;
    }
    String name = argument.getArgumentName().getAsName().asString();
    return parameters.stream().anyMatch(parameter -> name.equals(parameter.getName()));
  }

  private static boolean typesFit(
      List<? extends ValueArgument> arguments, List<KtParameter> parameters) {
    int compared = Math.min(arguments.size(), parameters.size());
    for (int index = 0; index < compared; index++) {
      ValueArgument argument = arguments.get(index);
      KtParameter parameter = parameters.get(index);
      if (argument.isNamed() || parameter.isVarArg()) {
        return true;
      }
      if (!accepts(parameter, LiteralType.of(argument.getArgumentExpression()))) {
        return false;
      }
    }
    return true;
  }

  private static boolean accepts(KtParameter parameter, @Nullable LiteralType literal) {
    KtTypeReference type = parameter.getTypeReference();
    if (literal == null || type == null) {
      return true;
    }
    String written = withoutTypeArguments(type.getText()).replace("?", "").trim();
    return literal.fits(written.substring(written.lastIndexOf('.') + 1));
  }
}
