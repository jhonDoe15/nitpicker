import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.ConstantDynamic;
import org.objectweb.asm.Handle;
import org.objectweb.asm.Label;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;

/**
 * Writes the class files of {@code engine/tests/fixtures/bytecode/classes/made} that javac does not produce:
 * subroutines ({@code jsr}/{@code ret}, more of them in {@link Subroutines}), a dynamic constant, wide instructions
 * and code the frame analysis rejects.
 * Run it with the ASM jar on the class path and the output folder as its argument.
 */
public final class Fixtures {
  private Fixtures() {}

  public static void main(String[] args) throws IOException {
    Path out = Paths.get(args[0], "made");
    Files.createDirectories(out);
    Files.write(out.resolve("Old.class"), old());
    Files.write(out.resolve("Odd.class"), odd());
    Subroutines.write(Paths.get(args[0]));
  }

  /** A Java 1.4 class: a finally block compiled as a subroutine. */
  private static byte[] old() {
    ClassWriter writer = new ClassWriter(0);
    writer.visit(Opcodes.V1_4, Opcodes.ACC_PUBLIC, "made/Old", null, "java/lang/Object", null);
    MethodVisitor method = writer.visitMethod(Opcodes.ACC_STATIC, "cleanup", "(I)I", null, null);
    Label subroutine = new Label();
    method.visitCode();
    method.visitVarInsn(Opcodes.ILOAD, 0);
    method.visitVarInsn(Opcodes.ISTORE, 1);
    method.visitJumpInsn(Opcodes.JSR, subroutine);
    method.visitVarInsn(Opcodes.ILOAD, 1);
    method.visitInsn(Opcodes.IRETURN);
    method.visitLabel(subroutine);
    method.visitVarInsn(Opcodes.ASTORE, 2);
    method.visitIincInsn(1, 1);
    method.visitVarInsn(Opcodes.RET, 2);
    method.visitMaxs(1, 3);
    method.visitEnd();
    MethodVisitor plain = writer.visitMethod(Opcodes.ACC_STATIC, "plain", "()I", null, null);
    plain.visitCode();
    plain.visitInsn(Opcodes.ICONST_3);
    plain.visitInsn(Opcodes.IRETURN);
    plain.visitMaxs(1, 0);
    plain.visitEnd();
    writer.visitEnd();
    return writer.toByteArray();
  }

  private static byte[] odd() {
    ClassWriter writer = new ClassWriter(0);
    writer.visit(Opcodes.V17, Opcodes.ACC_PUBLIC | Opcodes.ACC_SUPER, "made/Odd", null, "java/lang/Object", null);
    Handle bootstrap = new Handle(Opcodes.H_INVOKESTATIC, "java/lang/invoke/ConstantBootstraps", "nullConstant",
        "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;", false);
    Handle wideBootstrap = new Handle(Opcodes.H_INVOKESTATIC, "made/Odd", "make",
        "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;J)J", false);
    MethodVisitor dynamic = writer.visitMethod(Opcodes.ACC_STATIC, "dynamic", "()J", null, null);
    dynamic.visitCode();
    dynamic.visitLdcInsn(new ConstantDynamic("nothing", "Ljava/lang/Object;", bootstrap));
    dynamic.visitInsn(Opcodes.POP);
    dynamic.visitLdcInsn(new ConstantDynamic("wide", "J", wideBootstrap, 5L));
    dynamic.visitInsn(Opcodes.LRETURN);
    dynamic.visitMaxs(2, 0);
    dynamic.visitEnd();

    MethodVisitor wide = writer.visitMethod(Opcodes.ACC_STATIC, "wide", "()I", null, null);
    wide.visitCode();
    wide.visitInsn(Opcodes.ICONST_0);
    wide.visitVarInsn(Opcodes.ISTORE, 300);
    wide.visitIincInsn(300, 1000);
    wide.visitIincInsn(300, -1);
    wide.visitLdcInsn(2.5);
    wide.visitVarInsn(Opcodes.DSTORE, 301);
    wide.visitVarInsn(Opcodes.ILOAD, 300);
    wide.visitInsn(Opcodes.IRETURN);
    wide.visitMaxs(2, 303);
    wide.visitEnd();

    MethodVisitor stack = writer.visitMethod(Opcodes.ACC_STATIC, "stack", "(JI)V", null, null);
    stack.visitCode();
    for (int opcode : new int[] {Opcodes.DUP2, Opcodes.DUP2_X2, Opcodes.POP2, Opcodes.POP2}) {
      stack.visitVarInsn(Opcodes.LLOAD, 0);
      stack.visitInsn(opcode);
    }
    stack.visitVarInsn(Opcodes.ILOAD, 2);
    stack.visitVarInsn(Opcodes.LLOAD, 0);
    stack.visitInsn(Opcodes.DUP2_X1);
    stack.visitInsn(Opcodes.POP2);
    for (int opcode : new int[] {Opcodes.DUP_X2, Opcodes.POP, Opcodes.POP2}) {
      stack.visitInsn(opcode);
    }
    stack.visitVarInsn(Opcodes.ILOAD, 2);
    stack.visitVarInsn(Opcodes.ILOAD, 2);
    int[] singles = {Opcodes.SWAP, Opcodes.DUP_X1, Opcodes.DUP_X2, Opcodes.DUP2_X1, Opcodes.DUP2_X2, Opcodes.DUP2,
        Opcodes.DUP};
    for (int opcode : singles) {
      stack.visitInsn(opcode);
    }
    stack.visitInsn(Opcodes.RETURN);
    stack.visitMaxs(16, 3);
    stack.visitEnd();

    rejected(writer, "underflow", Opcodes.POP);
    rejected(writer, "fallsOff", Opcodes.NOP);
    MethodVisitor overflow = writer.visitMethod(Opcodes.ACC_STATIC, "overflow", "()V", null, null);
    overflow.visitCode();
    overflow.visitInsn(Opcodes.ICONST_0);
    overflow.visitInsn(Opcodes.ICONST_0);
    overflow.visitInsn(Opcodes.RETURN);
    overflow.visitMaxs(1, 0);
    overflow.visitEnd();
    MethodVisitor heights = writer.visitMethod(Opcodes.ACC_STATIC, "heights", "(I)V", null, null);
    Label join = new Label();
    heights.visitCode();
    heights.visitVarInsn(Opcodes.ILOAD, 0);
    heights.visitJumpInsn(Opcodes.IFEQ, join);
    heights.visitInsn(Opcodes.ICONST_0);
    heights.visitLabel(join);
    heights.visitInsn(Opcodes.RETURN);
    heights.visitMaxs(1, 1);
    heights.visitEnd();
    MethodVisitor returns = writer.visitMethod(Opcodes.ACC_STATIC, "returns", "()I", null, null);
    returns.visitCode();
    returns.visitInsn(Opcodes.RETURN);
    returns.visitMaxs(0, 0);
    returns.visitEnd();
    MethodVisitor handler = writer.visitMethod(Opcodes.ACC_STATIC, "handler", "(Ljava/lang/Object;)V", null, null);
    Label start = new Label();
    Label end = new Label();
    handler.visitCode();
    handler.visitTryCatchBlock(start, end, start, null);
    handler.visitTryCatchBlock(start, end, end, "java/lang/Error");
    handler.visitVarInsn(Opcodes.ALOAD, 0);
    handler.visitLabel(start);
    handler.visitVarInsn(Opcodes.ASTORE, 0);
    handler.visitVarInsn(Opcodes.ALOAD, 0);
    handler.visitLabel(end);
    handler.visitInsn(Opcodes.POP);
    handler.visitInsn(Opcodes.RETURN);
    handler.visitMaxs(1, 1);
    handler.visitEnd();
    writer.visitEnd();
    return writer.toByteArray();
  }

  private static void rejected(ClassWriter writer, String name, int opcode) {
    MethodVisitor method = writer.visitMethod(Opcodes.ACC_STATIC, name, "()V", null, null);
    method.visitCode();
    method.visitInsn(opcode);
    method.visitMaxs(1, 0);
    method.visitEnd();
  }
}
