package org.gradle.api.provider;
public interface Property<T> extends Provider<T> { Property<T> convention(T value); }
