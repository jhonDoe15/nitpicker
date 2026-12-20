package fp;

import javax.inject.Inject;
import org.gradle.api.DefaultTask;
import org.gradle.api.Plugin;

abstract class GenerateTask extends DefaultTask {
  @Inject
  public GenerateTask(String layout) {}

  @Inject
  protected abstract Object getFs();

  @Inject
  public abstract Object getObjects();
}

abstract class CheckTask extends GenerateTask {
  @Inject
  public CheckTask() {
    super("");
  }

  @Inject
  public abstract Object getOther();
}

abstract class Base<T> implements Plugin<T> {
  @Inject
  public Base() {}

  @Inject
  public abstract Object getServices();

  public void apply(T target) {}
}

abstract class Service {
  @Inject
  public Service() {}

  @Inject
  public abstract Object getRepository();

  @Inject
  protected void init() {}
}

class Holder {
  abstract static class Nested extends DefaultTask {
    @Inject
    public abstract Object getNested();
  }

  abstract static class Plain {
    @Inject
    public abstract Object getPlain();
  }
}
