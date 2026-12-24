package nitpicker.kotlinpsi.facts.calls;

import java.util.ArrayList;
import java.util.List;
import org.jetbrains.kotlin.psi.KtLambdaArgument;
import org.jetbrains.kotlin.psi.ValueArgument;
import org.jetbrains.kotlin.psi.ValueArgumentName;

record Arguments(int positional, List<String> named, boolean spread, boolean lambda) {
  static Arguments of(List<? extends ValueArgument> arguments) {
    List<String> named = new ArrayList<>();
    int lambdas = 0;
    boolean spread = false;
    for (ValueArgument argument : arguments) {
      spread |= argument.getSpreadElement() != null;
      ValueArgumentName name = argument.getArgumentName();
      if (name != null) {
        named.add(name.getAsName().asString());
      } else if (argument instanceof KtLambdaArgument) {
        lambdas++;
      }
    }
    int positional = arguments.size() - named.size() - lambdas;
    return new Arguments(positional, named, spread, lambdas > 0);
  }
}
