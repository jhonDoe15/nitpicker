package nitpicker.kotlinpsi.facts.declare;

import static nitpicker.kotlinpsi.syntax.Psi.annotationEntries;
import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.annotationTexts;
import static nitpicker.kotlinpsi.syntax.Psi.m;
import static nitpicker.kotlinpsi.syntax.Psi.withoutTypeArguments;
import static nitpicker.kotlinpsi.syntax.Signatures.genericSupers;
import static nitpicker.kotlinpsi.syntax.Signatures.typeBounds;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.stream.Stream;
import nitpicker.kotlinpsi.facts.declare.signature.Parameters;
import nitpicker.kotlinpsi.facts.declare.signature.Visibility;
import nitpicker.kotlinpsi.facts.source.Collected;
import nitpicker.kotlinpsi.facts.source.Collected.Kind;
import nitpicker.kotlinpsi.facts.source.FileContext;
import nitpicker.kotlinpsi.facts.tree.Frames;
import nitpicker.kotlinpsi.syntax.Frame;
import nitpicker.kotlinpsi.syntax.Nullable;
import org.jetbrains.kotlin.lexer.KtTokens;
import org.jetbrains.kotlin.psi.KtClass;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtEnumEntry;
import org.jetbrains.kotlin.psi.KtObjectDeclaration;
import org.jetbrains.kotlin.psi.KtPrimaryConstructor;
import org.jetbrains.kotlin.psi.KtSuperTypeCallEntry;
import org.jetbrains.kotlin.psi.KtSuperTypeListEntry;

public final class Classes {
  private static final String SUPERS = "supers";

  private final FileContext context;
  private final Collected collected;
  private final Parameters parameters;

  public Classes(FileContext context, Collected collected) {
    this.context = context;
    this.collected = collected;
    this.parameters = new Parameters(context);
  }

  public static Frame literal(KtClassOrObject declaration, @Nullable Frame frame) {
    return new Frame(frame, m("k", Frames.OBJECT, SUPERS, supertypes(declaration)));
  }

  public Frame declare(KtClassOrObject klass, @Nullable Frame frame) {
    String name = klass.getName();
    Object owner = Frames.ownerOf(frame);
    String qualified = owner == null ? name : owner + "." + name;
    collected.add(Kind.CLASSES, describe(klass, qualified, frame));
    return new Frame(
        frame,
        m(
            "k",
            Frames.CLASS,
            "name",
            name,
            Frames.QUALIFIED,
            qualified,
            SUPERS,
            supertypes(klass),
            Visibility.KEY,
            Visibility.of(klass),
            "object",
            klass instanceof KtObjectDeclaration,
            "annotations",
            annotationNames(klass)));
  }

  private Map<String, Object> describe(
      KtClassOrObject klass, String qualified, @Nullable Frame frame) {
    KtPrimaryConstructor primary = klass.getPrimaryConstructor();
    String superClass = superClass(klass);
    return m(
        "name",
        klass.getName(),
        Frames.QUALIFIED,
        qualified,
        "kind",
        kindOf(klass),
        "line",
        context.nameLine(klass),
        "data",
        klass instanceof KtClass declared && declared.isData(),
        "open",
        isOpen(klass),
        "local",
        klass.isLocal(),
        Visibility.KEY,
        Visibility.effective(Visibility.of(klass), frame),
        "constructorVisibility",
        primary == null ? Visibility.PUBLIC : Visibility.of(primary),
        "annotations",
        annotationTexts(klass),
        SUPERS,
        supertypes(klass),
        "superCall",
        superClass != null,
        "primaryParameters",
        parameters.describe(klass.getPrimaryConstructorParameters()),
        "entries",
        entries(klass),
        "superClass",
        superClass,
        "constructorAnnotations",
        primary == null ? null : annotationEntries(primary),
        "genericSupers",
        genericSupers(klass),
        "typeBounds",
        typeBounds(klass.getTypeParameters()));
  }

  private static String kindOf(KtClassOrObject klass) {
    if (klass instanceof KtClass declared && declared.isInterface()) {
      return "interface";
    }
    if (klass instanceof KtObjectDeclaration object) {
      return object.isCompanion() ? "companion" : Frames.OBJECT;
    }
    return klass.hasModifier(KtTokens.ENUM_KEYWORD) ? "enum" : Frames.CLASS;
  }

  private static boolean isOpen(KtClassOrObject klass) {
    return Stream.of(KtTokens.OPEN_KEYWORD, KtTokens.ABSTRACT_KEYWORD, KtTokens.SEALED_KEYWORD)
        .anyMatch(klass::hasModifier);
  }

  private static List<Object> entries(KtClassOrObject klass) {
    List<Object> entries = new ArrayList<>();
    for (KtDeclaration member : klass.getDeclarations()) {
      if (member instanceof KtEnumEntry) {
        entries.add(member.getName());
      }
    }
    return entries;
  }

  private static List<Object> supertypes(KtClassOrObject klass) {
    List<Object> supers = new ArrayList<>();
    for (KtSuperTypeListEntry entry : klass.getSuperTypeListEntries()) {
      supers.add(typeOf(entry));
    }
    return supers;
  }

  private static @Nullable String superClass(KtClassOrObject klass) {
    for (KtSuperTypeListEntry entry : klass.getSuperTypeListEntries()) {
      if (entry instanceof KtSuperTypeCallEntry) {
        return typeOf(entry);
      }
    }
    return null;
  }

  private static String typeOf(KtSuperTypeListEntry entry) {
    return withoutTypeArguments(entry.getTypeReference().getText()).trim();
  }
}
