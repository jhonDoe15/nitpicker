package p;
import javax.annotation.CheckForNull;
import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Properties;
import org.jetbrains.annotations.NotNull;
public class Jdk {
  static class E1 { public boolean equals(@Nonnull Object o) { return true; } public int hashCode(){return 1;} }
  static class E2 { public boolean equals(@Nullable Object o) { return true; } public int hashCode(){return 1;} }
  static class E3 { @CheckForNull public String toString() { return null; } }
  static class E4 { @Nonnull public String toString() { return ""; } }
  static class E5 extends HashMap<String,String> { public String get(@Nonnull Object k) { return k.toString(); } @CheckForNull public String put(@Nonnull String k, @Nonnull String v) { return null; } }
  static class E6 implements Iterator<String> { public boolean hasNext() { return false; } @CheckForNull public String next() { return null; } }
  static class E7 extends Properties { public String getProperty(@Nonnull String k) { return k; } }
  static class E8 extends Object { protected void finalize() {} @CheckForNull protected Object clone() { return null; } }
  static class E9 extends Exception { @CheckForNull public String getMessage() { return null; } }
  static class E11 extends java.io.InputStream { public int read() { return 0; } public int read(@Nonnull byte[] b) { return 0; } }
  static class E12 implements Comparable<String> { public int compareTo(@Nonnull String s) { return 0; } }
  static class E13 implements CharSequence { public int length(){return 0;} public char charAt(int i){return 'a';} public CharSequence subSequence(int a,int b){return this;} @CheckForNull public String toString(){return null;} }
}
