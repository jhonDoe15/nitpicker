package kit;

import lombok.experimental.SuperBuilder;

public class Custom {
  @SuperBuilder
  public static class Parent {
    int size;

    public abstract static class ParentBuilder<C extends Parent, B extends ParentBuilder<C, B>> {
      public B reset() {
        size = 0;
        return self();
      }
    }
  }

  @SuperBuilder
  public static class Child extends Parent {
    double weight;

    private static final class ChildBuilderImpl extends ChildBuilder<Child, ChildBuilderImpl> {
      @Override
      public Child build() {
        this.reset();
        this.weight(2.0);
        this.size(3);
        return new Child(this);
      }
    }
  }
}
