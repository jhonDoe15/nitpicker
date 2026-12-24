package passes;

public class Pass {
  private final Ctx own = new Ctx();

  boolean asks(Ctx ctx) {
    return ctx.index.knows("a") && ctx.getClock().isPast(1) && ((ctx.index)).knows("b");
  }

  boolean asksOwn() {
    return own.index.knows("a") && this.own.getClock().isPast(1);
  }

  boolean replaced(Ctx ctx) {
    return ctx.next.knows("a") && ctx.ready();
  }

  boolean values(Ctx ctx) {
    return ctx.price.isZero()
        && ctx.fee.isWaived()
        && ctx.weight.isHeavy()
        && ctx.address.country().isEmpty()
        && ctx.mode.isQuick()
        && ctx.name.isEmpty()
        && ctx.tags.isEmpty();
  }

  boolean missing(Ctx ctx) {
    return ctx.index != null && ctx.getClock() == null;
  }

  boolean inspects(Ctx ctx) {
    return ctx.index.size > 1 && ctx.getClock().equals(null);
  }

  boolean both(Ctx ctx) {
    return ctx.index.knows("a") && ctx.index != own.index;
  }
}
