package nitpicker.designfacts.scope;

import java.util.Set;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.model.Unit;
import nitpicker.designfacts.syntax.Nullable;

public record Site(@Nullable TypeInfo owner, Unit unit, Set<String> typeVars) {}
