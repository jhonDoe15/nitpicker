package nitpicker.kotlinpsi.input;

import org.jetbrains.kotlin.psi.KtFile;

public record ParsedSource(KtFile file, String text, String relative, boolean test) {}
