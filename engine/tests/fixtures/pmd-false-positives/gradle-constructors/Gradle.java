import javax.inject.Inject;
import org.gradle.api.DefaultTask;
import org.gradle.api.model.ObjectFactory;
import org.gradle.api.provider.Property;
abstract class ImageSpec {
  @Inject
  ImageSpec(ObjectFactory objects) {
    getEnabled().convention(false);
    getObjects();
  }
  public abstract Property<Boolean> getEnabled();
  @Inject
  protected abstract ObjectFactory getObjects();
}
abstract class PackTask extends DefaultTask {
  PackTask() {
    getProject().getLogger();
    init();
  }
  protected void init() {}
}
abstract class Overloads {
  Overloads() {
    getName(1);
  }
  public abstract Property<String> getName();
  public String getName(int index) { return ""; }
}
abstract class BaseTask extends DefaultTask {
  protected void prepare() {}
}
abstract class Plain {
  Plain() {
    init();
    getName();
  }
  protected void init() {}
  public abstract String getName();
}
abstract class Child extends BaseTask {
  Child() {
    prepare();
    getProject();
  }
}
