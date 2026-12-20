package fp;

import org.springframework.boot.autoconfigure.condition.AnyNestedCondition;
import org.springframework.boot.autoconfigure.condition.ConditionalOnBean;
import org.springframework.context.annotation.Conditional;

class Conditions {
  static class OnAnySource extends AnyNestedCondition {
    OnAnySource() {
      super(0);
    }

    private static final class Helper {}
    private static final class AlsoUnused {}

    @ConditionalOnBean(String.class)
    private static final class HasUrl {}
  }

  @Conditional
  private static class Marked {}

  @ConditionalOnBean
  private static class OnBean {}

  @Conditional
  @interface OnFlag {}

  @OnFlag
  private static class Flagged {}

  static class Holder {
    private static class Leftover {}

    private static class Dead {}
  }

  @OnFlag
  @interface OnFeature {}

  @OnFeature
  private static class Feature {}

  @Conditional
  private static class Composite {
    private static class HelperInside {}
  }
}
