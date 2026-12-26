package p;
import java.util.*;
interface Shapes {
  Object a(List<String> b) throws Exception;
  Object b(List<?> b) throws Exception;
  Object c(List<? extends Number> b) throws Exception;
  Object d(Map<String, ?> b) throws Exception;
  Object e(String[] b) throws Exception;
  Object f(List b) throws Exception;
  Object g(List<List<String>> b) throws Exception;
  Object h(Class<?> c, int x) throws Exception;
  <T> Object i(List<T> b) throws Exception;
  Object j(Map.Entry<String, String> b) throws Exception;
}
class ShapesC implements Shapes {
  public Object a(List<String> b) throws Exception { return null; }
  public Object b(List<?> b) throws Exception { return null; }
  public Object c(List<? extends Number> b) throws Exception { return null; }
  public Object d(Map<String, ?> b) throws Exception { return null; }
  public Object e(String[] b) throws Exception { return null; }
  public Object f(List b) throws Exception { return null; }
  public Object g(List<List<String>> b) throws Exception { return null; }
  public Object h(Class<?> c, int x) throws Exception { return null; }
  public <T> Object i(List<T> b) throws Exception { return null; }
  public Object j(Map.Entry<String, String> b) throws Exception { return null; }
}
