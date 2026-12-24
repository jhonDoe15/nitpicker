package nitpicker.errorprone.generated.positions;

import com.sun.source.tree.Tree;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

public final class TreePositions {
  private static final String TREE = "com.sun.tools.javac.tree.JCTree";
  private static final Method START = method("getStartPosition");
  private static final Method PREFERRED = method("getPreferredPosition");
  private static final Field POSITION = field("pos");

  private TreePositions() {}

  public static String key(Tree tree) {
    return tree.getKind() + ":" + start(tree) + ":" + preferred(tree);
  }

  public static long start(Tree tree) {
    return read(tree, START);
  }

  public static long preferred(Tree tree) {
    return read(tree, PREFERRED);
  }

  static int own(Tree tree) {
    try {
      return POSITION.getInt(tree);
    } catch (ReflectiveOperationException unreachable) {
      throw new IllegalStateException(unreachable);
    }
  }

  static void set(Tree tree, int at) {
    try {
      POSITION.setInt(tree, at);
    } catch (ReflectiveOperationException unreachable) {
      throw new IllegalStateException(unreachable);
    }
  }

  private static long read(Tree tree, Method position) {
    try {
      return ((Number) position.invoke(tree)).longValue();
    } catch (ReflectiveOperationException unreachable) {
      throw new IllegalStateException(unreachable);
    }
  }

  private static Method method(String name) {
    try {
      return Class.forName(TREE).getMethod(name);
    } catch (ReflectiveOperationException missing) {
      throw new IllegalStateException(missing);
    }
  }

  private static Field field(String name) {
    try {
      return Class.forName(TREE).getField(name);
    } catch (ReflectiveOperationException missing) {
      throw new IllegalStateException(missing);
    }
  }
}
