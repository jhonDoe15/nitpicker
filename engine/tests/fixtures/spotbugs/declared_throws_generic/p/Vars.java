package p;
import java.util.*;
interface VarsU<T> { Object f(T[] t) throws Exception; Object z(List<T> l) throws Exception; Object s(List<String> l) throws Exception; List<String> r() throws Exception; }
interface VarsB<T extends Number> { Object f(T[] t) throws Exception; Object z(List<T> l) throws Exception; List<String> r() throws Exception; }
class VarsCU implements VarsU<String> {
  public Object f(String[] t) throws Exception { return null; }
  public Object z(List<String> l) throws Exception { return null; }
  public Object s(List<String> l) throws Exception { return null; }
  public List<String> r() throws Exception { return null; }
}
class VarsCB implements VarsB<Integer> {
  public Object f(Integer[] t) throws Exception { return null; }
  public Object z(List<Integer> l) throws Exception { return null; }
  public List<String> r() throws Exception { return null; }
}
interface VarsN { List b() throws Exception; Object c() throws Exception; Object[] d() throws Exception; }
class VarsCN implements VarsN {
  public List<String> b() throws Exception { return null; }
  public String c() throws Exception { return null; }
  public String[] d() throws Exception { return null; }
}
