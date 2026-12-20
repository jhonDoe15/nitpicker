package org.gradle.sample;

import javax.inject.Inject;

abstract class Mine {
  @Inject
  public abstract Object getX();
}
