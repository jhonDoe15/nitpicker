// Lists the public classes of the exported packages of java.base, nested ones included, one per line.
// Run on JDK 21: java ListJavaBase.java > java-base-classes.txt
import java.util.*;
public class ListJavaBase {
  static TreeSet<String> out=new TreeSet<>();
  static void walk(Class<?> c){
    if(!java.lang.reflect.Modifier.isPublic(c.getModifiers())) return;
    out.add(c.getCanonicalName());
    for(Class<?> n: c.getClasses()) walk(n);
  }
  public static void main(String[] a) throws Exception {
    var m=Object.class.getModule();
    var loader=ClassLoader.getPlatformClassLoader();
    var ref=ModuleLayer.boot().configuration().findModule("java.base").get().reference();
    try(var r=ref.open()){
      r.list().forEach(n->{
        if(!n.endsWith(".class")||n.contains("-")||n.contains("$")) return;
        String cn=n.substring(0,n.length()-6).replace('/','.');
        String pkg=cn.substring(0,Math.max(0,cn.lastIndexOf('.')));
        if(!m.isExported(pkg)) return;
        try{ walk(Class.forName(cn,false,null)); }catch(Throwable t){}
      });
    }
    out.forEach(System.out::println);
  }
}
