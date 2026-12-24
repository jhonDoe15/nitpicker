package nitpicker.kotlinpsi.design.value;

import nitpicker.kotlinpsi.design.model.Fun;
import nitpicker.kotlinpsi.design.resolve.Ctx;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.psi.KtExpression;

public final class Values {
  private final Keys keys;
  private final Mutations mutations;

  public Values(Ctx ctx, Fun function) {
    Locals locals = new Locals(ctx, function);
    this.keys = new Keys(ctx, function, locals);
    this.mutations = new Mutations(ctx, locals);
  }

  public @Nullable String key(@Nullable KtExpression value) {
    return keys.of(value);
  }

  public @Nullable String mutation(KtExpression value) {
    return mutations.of(value);
  }
}
