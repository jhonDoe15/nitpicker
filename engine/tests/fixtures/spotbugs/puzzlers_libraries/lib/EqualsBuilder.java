package lib;
import java.util.*;
public class EqualsBuilder { public static boolean reflectionEquals(Object a, Object b, Collection<String> c) { return true; } public static boolean reflectionEquals(Object a, Object b, String... c) { return true; } public static boolean other(Object a, Object b, Collection<String> c) { return true; } public boolean isEquals() { return true; } public EqualsBuilder append(Object a, Object b) { return this; } }
