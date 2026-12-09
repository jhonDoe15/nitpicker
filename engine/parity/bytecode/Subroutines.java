import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Label;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;

/**
 * Writes {@code made/Subroutines}, a Java 1.4 class whose methods use {@code jsr} and {@code ret} the ways old
 * compilers did (one subroutine called twice, nested subroutines with a long local, {@code finally} around a throw, a
 * switch inside a subroutine, and a loop that queries a repository before a {@code finally}), and the two
 * interfaces the last method needs. Called by {@link Fixtures}.
 */
final class Subroutines {
  private static final String ITEMS = "made/Items";
  private static final String REPOSITORY = "org/springframework/data/repository/Repository";

  private Subroutines() {}

  static void write(Path root) throws IOException {
    write(root, ITEMS, items());
    write(root, REPOSITORY, repository());
    write(root, "made/Subroutines", subroutines());
  }

  private static void write(Path root, String name, byte[] bytes) throws IOException {
    Path file = root.resolve(name + ".class");
    Files.createDirectories(file.getParent());
    Files.write(file, bytes);
  }

  private static byte[] repository() {
    ClassWriter writer = new ClassWriter(0);
    writer.visit(Opcodes.V1_4, Opcodes.ACC_PUBLIC | Opcodes.ACC_INTERFACE | Opcodes.ACC_ABSTRACT, REPOSITORY, null,
        "java/lang/Object", null);
    writer.visitEnd();
    return writer.toByteArray();
  }

  private static byte[] items() {
    ClassWriter writer = new ClassWriter(0);
    writer.visit(Opcodes.V1_4, Opcodes.ACC_PUBLIC | Opcodes.ACC_INTERFACE | Opcodes.ACC_ABSTRACT, ITEMS, null,
        "java/lang/Object", new String[] {REPOSITORY});
    writer.visitMethod(Opcodes.ACC_PUBLIC | Opcodes.ACC_ABSTRACT, "findById", "(Ljava/lang/Object;)Ljava/lang/Object;",
        null, null).visitEnd();
    writer.visitEnd();
    return writer.toByteArray();
  }

  private static byte[] subroutines() {
    ClassWriter writer = new ClassWriter(0);
    writer.visit(Opcodes.V1_4, Opcodes.ACC_PUBLIC | Opcodes.ACC_SUPER, "made/Subroutines", null, "java/lang/Object",
        null);
    writer.visitSource("Subroutines.java", null);
    twice(writer.visitMethod(Opcodes.ACC_STATIC, "twice", "(I)I", null, null));
    nested(writer.visitMethod(Opcodes.ACC_STATIC, "nested", "(J)J", null, null));
    guarded(writer.visitMethod(Opcodes.ACC_STATIC, "guarded", "(Ljava/lang/Object;)V", null, null));
    switching(writer.visitMethod(Opcodes.ACC_STATIC, "switching", "(I)I", null, null));
    deep(writer.visitMethod(Opcodes.ACC_STATIC, "deep", "(I)I", null, null));
    load(writer.visitMethod(Opcodes.ACC_PUBLIC | Opcodes.ACC_STATIC, "load", "(Ljava/util/List;L" + ITEMS + ";)V",
        null, null));
    writer.visitEnd();
    return writer.toByteArray();
  }

  /** One subroutine called from two places, changing a local both callers read. */
  private static void twice(MethodVisitor method) {
    Label subroutine = new Label();
    method.visitCode();
    method.visitVarInsn(Opcodes.ILOAD, 0);
    method.visitVarInsn(Opcodes.ISTORE, 1);
    method.visitJumpInsn(Opcodes.JSR, subroutine);
    method.visitIincInsn(1, 1);
    method.visitJumpInsn(Opcodes.JSR, subroutine);
    method.visitVarInsn(Opcodes.ILOAD, 1);
    method.visitInsn(Opcodes.IRETURN);
    method.visitLabel(subroutine);
    method.visitVarInsn(Opcodes.ASTORE, 2);
    method.visitIincInsn(1, 2);
    method.visitVarInsn(Opcodes.RET, 2);
    method.visitMaxs(1, 3);
    method.visitEnd();
  }

  /** A subroutine that writes a long local and calls a second one. */
  private static void nested(MethodVisitor method) {
    Label outer = new Label();
    Label inner = new Label();
    method.visitCode();
    method.visitVarInsn(Opcodes.LLOAD, 0);
    method.visitVarInsn(Opcodes.LSTORE, 2);
    method.visitJumpInsn(Opcodes.JSR, outer);
    method.visitVarInsn(Opcodes.LLOAD, 2);
    method.visitInsn(Opcodes.LRETURN);
    method.visitLabel(outer);
    method.visitVarInsn(Opcodes.ASTORE, 4);
    method.visitVarInsn(Opcodes.LLOAD, 2);
    method.visitInsn(Opcodes.LCONST_1);
    method.visitInsn(Opcodes.LADD);
    method.visitVarInsn(Opcodes.LSTORE, 2);
    method.visitJumpInsn(Opcodes.JSR, inner);
    method.visitVarInsn(Opcodes.RET, 4);
    method.visitLabel(inner);
    method.visitVarInsn(Opcodes.ASTORE, 5);
    method.visitInsn(Opcodes.ACONST_NULL);
    method.visitVarInsn(Opcodes.ASTORE, 6);
    method.visitVarInsn(Opcodes.RET, 5);
    method.visitMaxs(4, 7);
    method.visitEnd();
  }

  /** {@code try { value.hashCode(); } finally { if (value != null) value.toString(); }} as javac 1.4 wrote it. */
  private static void guarded(MethodVisitor method) {
    Label start = new Label();
    Label end = new Label();
    Label handler = new Label();
    Label cleanup = new Label();
    Label skip = new Label();
    method.visitCode();
    method.visitTryCatchBlock(start, end, handler, null);
    method.visitLabel(start);
    method.visitVarInsn(Opcodes.ALOAD, 0);
    method.visitMethodInsn(Opcodes.INVOKEVIRTUAL, "java/lang/Object", "hashCode", "()I", false);
    method.visitInsn(Opcodes.POP);
    method.visitLabel(end);
    method.visitJumpInsn(Opcodes.JSR, cleanup);
    method.visitInsn(Opcodes.RETURN);
    method.visitLabel(handler);
    method.visitVarInsn(Opcodes.ASTORE, 1);
    method.visitJumpInsn(Opcodes.JSR, cleanup);
    method.visitVarInsn(Opcodes.ALOAD, 1);
    method.visitInsn(Opcodes.ATHROW);
    method.visitLabel(cleanup);
    method.visitVarInsn(Opcodes.ASTORE, 2);
    method.visitVarInsn(Opcodes.ALOAD, 0);
    method.visitJumpInsn(Opcodes.IFNULL, skip);
    method.visitVarInsn(Opcodes.ALOAD, 0);
    method.visitMethodInsn(Opcodes.INVOKEVIRTUAL, "java/lang/Object", "toString", "()Ljava/lang/String;", false);
    method.visitInsn(Opcodes.POP);
    method.visitLabel(skip);
    method.visitVarInsn(Opcodes.RET, 2);
    method.visitMaxs(1, 3);
    method.visitEnd();
  }

  /** A switch inside a subroutine; its default target is followed first when the subroutines are found. */
  private static void switching(MethodVisitor method) {
    Label subroutine = new Label();
    Label one = new Label();
    Label two = new Label();
    Label other = new Label();
    Label done = new Label();
    method.visitCode();
    method.visitJumpInsn(Opcodes.JSR, subroutine);
    method.visitVarInsn(Opcodes.ILOAD, 0);
    method.visitInsn(Opcodes.IRETURN);
    method.visitLabel(subroutine);
    method.visitVarInsn(Opcodes.ASTORE, 1);
    method.visitVarInsn(Opcodes.ILOAD, 0);
    method.visitTableSwitchInsn(0, 1, other, one, two);
    method.visitLabel(one);
    method.visitIincInsn(0, 1);
    method.visitJumpInsn(Opcodes.GOTO, done);
    method.visitLabel(two);
    method.visitIincInsn(0, 2);
    method.visitJumpInsn(Opcodes.GOTO, done);
    method.visitLabel(other);
    method.visitInsn(Opcodes.ICONST_0);
    method.visitVarInsn(Opcodes.ISTORE, 0);
    method.visitLabel(done);
    method.visitVarInsn(Opcodes.RET, 1);
    method.visitMaxs(1, 2);
    method.visitEnd();
  }

  /**
   * A subroutine whose switch reaches a second subroutine from its default target first and from a case later, and
   * which catches inside itself: the order the subroutines are found in and a handler merge inside a subroutine.
   */
  private static void deep(MethodVisitor method) {
    Label outer = new Label();
    Label inner = new Label();
    Label one = new Label();
    Label other = new Label();
    Label done = new Label();
    Label start = new Label();
    Label end = new Label();
    Label handler = new Label();
    method.visitCode();
    method.visitTryCatchBlock(start, end, handler, "java/lang/RuntimeException");
    method.visitJumpInsn(Opcodes.JSR, outer);
    method.visitVarInsn(Opcodes.ILOAD, 0);
    method.visitInsn(Opcodes.IRETURN);
    method.visitLabel(outer);
    method.visitVarInsn(Opcodes.ASTORE, 1);
    method.visitVarInsn(Opcodes.ILOAD, 0);
    method.visitTableSwitchInsn(0, 0, other, one);
    method.visitLabel(one);
    method.visitJumpInsn(Opcodes.JSR, inner);
    method.visitJumpInsn(Opcodes.GOTO, done);
    method.visitLabel(other);
    method.visitJumpInsn(Opcodes.JSR, inner);
    method.visitLabel(start);
    method.visitInsn(Opcodes.ICONST_0);
    method.visitInsn(Opcodes.ICONST_0);
    method.visitInsn(Opcodes.IDIV);
    method.visitVarInsn(Opcodes.ISTORE, 0);
    method.visitLabel(end);
    method.visitJumpInsn(Opcodes.GOTO, done);
    method.visitLabel(handler);
    method.visitVarInsn(Opcodes.ASTORE, 3);
    method.visitIincInsn(0, 5);
    method.visitLabel(done);
    method.visitVarInsn(Opcodes.RET, 1);
    method.visitLabel(inner);
    method.visitVarInsn(Opcodes.ASTORE, 2);
    method.visitIincInsn(0, 1);
    method.visitVarInsn(Opcodes.RET, 2);
    method.visitMaxs(2, 4);
    method.visitEnd();
  }

  /** {@code try { for (Iterator it = ids.iterator(); it.hasNext();) items.findById(it.next()); } finally {}}. */
  private static void load(MethodVisitor method) {
    Label loop = new Label();
    Label done = new Label();
    Label cleanup = new Label();
    method.visitCode();
    line(method, 10);
    method.visitVarInsn(Opcodes.ALOAD, 0);
    method.visitMethodInsn(Opcodes.INVOKEINTERFACE, "java/util/List", "iterator", "()Ljava/util/Iterator;", true);
    method.visitVarInsn(Opcodes.ASTORE, 2);
    method.visitLabel(loop);
    line(method, 11);
    method.visitVarInsn(Opcodes.ALOAD, 2);
    method.visitMethodInsn(Opcodes.INVOKEINTERFACE, "java/util/Iterator", "hasNext", "()Z", true);
    method.visitJumpInsn(Opcodes.IFEQ, done);
    line(method, 12);
    method.visitVarInsn(Opcodes.ALOAD, 1);
    method.visitVarInsn(Opcodes.ALOAD, 2);
    method.visitMethodInsn(Opcodes.INVOKEINTERFACE, "java/util/Iterator", "next", "()Ljava/lang/Object;", true);
    method.visitMethodInsn(Opcodes.INVOKEINTERFACE, ITEMS, "findById", "(Ljava/lang/Object;)Ljava/lang/Object;", true);
    method.visitInsn(Opcodes.POP);
    method.visitJumpInsn(Opcodes.GOTO, loop);
    method.visitLabel(done);
    line(method, 14);
    method.visitJumpInsn(Opcodes.JSR, cleanup);
    method.visitInsn(Opcodes.RETURN);
    method.visitLabel(cleanup);
    method.visitVarInsn(Opcodes.ASTORE, 3);
    method.visitVarInsn(Opcodes.RET, 3);
    method.visitMaxs(2, 4);
    method.visitEnd();
  }

  private static void line(MethodVisitor method, int line) {
    Label here = new Label();
    method.visitLabel(here);
    method.visitLineNumber(line, here);
  }
}
