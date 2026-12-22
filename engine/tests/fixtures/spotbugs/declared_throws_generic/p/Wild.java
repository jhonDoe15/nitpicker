package p;
import java.util.*;
interface Wild1 { Object f(List<?> b) throws Exception; Object g(int x) throws Exception; }
abstract class WildAB1 implements Wild1 {
  public Object f(List<?> b) throws Exception { return null; }
  public Object g(int x) throws Exception { return null; }
}
class WildC1 extends WildAB1 {
  public Object f(List<?> b) throws Exception { return null; }
  public Object g(int x) throws Exception { return null; }
}
class WildS3 { public Object g(int x) throws Exception { return null; } }
class WildC3 extends WildS3 { public Object g(int x) throws Exception { return null; } }
interface WildI6 { default Object g(int x) throws Exception { return null; } }
class WildS6 implements WildI6 { public Object g(int x) throws Exception { return null; } }
class WildC6 extends WildS6 { public Object g(int x) throws Exception { return null; } }
