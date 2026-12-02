package shop;

import kotlin.Metadata;
import org.springframework.context.annotation.Configuration;

@Configuration
public class ConfigWithFacade {}

/** A file facade that shares its file with an allowed class: not reported. */
@Metadata(k = 2)
class ConfigWithFacadeKt {}

/** Not a file facade (kind 1), so the shared file does not help. */
@Metadata(k = 1)
class PlainKotlinClass {}
