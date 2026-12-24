package nitpicker.host.load;

import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;

public final class HostLoader extends URLClassLoader {
  static {
    registerAsParallelCapable();
  }

  private final OpenJars jars = new OpenJars();

  public HostLoader(URL... urls) {
    super("tool", urls, ClassLoader.getPlatformClassLoader());
  }

  @Override
  public void close() {
    try {
      super.close();
    } catch (IOException nothingWasWritten) {
      return;
    } finally {
      jars.close();
    }
  }

  @Override
  protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
    if (Exit.class.getName().equals(name)) {
      return Exit.class;
    }
    return super.loadClass(name, resolve);
  }

  @Override
  protected Class<?> findClass(String name) throws ClassNotFoundException {
    String path = name.replace('.', '/') + ".class";
    URL resource = findResource(path);
    if (resource == null) {
      throw new ClassNotFoundException(name);
    }
    try {
      ToolClass source = ToolClass.of(resource, path, jars);
      definePackageOf(name, source);
      return defineClass(name, source.code(), source.origin());
    } catch (IOException failure) {
      throw new ClassNotFoundException(name, failure);
    }
  }

  private void definePackageOf(String className, ToolClass source) {
    int dot = className.lastIndexOf('.');
    if (dot < 0 || getDefinedPackage(className.substring(0, dot)) != null) {
      return;
    }
    try {
      definePackage(className.substring(0, dot), source.manifest(), source.origin().getLocation());
    } catch (IllegalArgumentException alreadyDefined) {
      return;
    }
  }
}
