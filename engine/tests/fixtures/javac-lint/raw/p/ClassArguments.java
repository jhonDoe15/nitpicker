package p;
import java.util.*;
public class ClassArguments {
    Class<List>[] arr = null;
    Class<? extends List> wild = null;
    Map<String, Class<List>> nested = null;
    void m(Class<List> p) { Class<List> local = List.class; Object o = (Class<List>) null; for (Class<List> c : new ArrayList<Class<List>>()) {} }
    Class<List> ret() { return null; }
    <T extends Class<List>> void bound() {}
    Object x = new ArrayList<Class<List>>();
}
