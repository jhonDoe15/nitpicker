import java.io.InputStream;
class Plain {
  ClassLoader loader;
  boolean ours(Class<?> c) { return c.getClassLoader() == this.loader; }
  InputStream res() { return Plain.class.getClassLoader().getResourceAsStream("t.txt"); }
}
