package org.example.lib;

import org.springframework.boot.autoconfigure.AutoConfiguration;
import org.springframework.context.annotation.ComponentScan;

@AutoConfiguration
@ComponentScan("org.example.lib")
class LibAutoConfig {
}

@AutoConfiguration
@ComponentScan(basePackages = {"org.example.lib.web", "org.example.lib"})
class BelowAutoConfig {
}

@AutoConfiguration
@ComponentScan
class OwnPackageAutoConfig {
}

@AutoConfiguration
@ComponentScan("org.example")
class ReachingAutoConfig {
}

@AutoConfiguration
@ComponentScan("org.example.library")
class SiblingAutoConfig {
}

@AutoConfiguration
@ComponentScan(basePackageClasses = LibAutoConfig.class)
class ClassesAutoConfig {
}

@AutoConfiguration
@ComponentScan(Packages.ROOT)
class ConstantAutoConfig {
}

@AutoConfiguration
@ComponentScan({"org.example.lib", Packages.ROOT})
class MixedAutoConfig {
}

final class Packages {
    static final String ROOT = "org.example";
}
