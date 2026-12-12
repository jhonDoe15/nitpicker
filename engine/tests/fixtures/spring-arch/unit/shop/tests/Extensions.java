package shop.tests;

import org.junit.jupiter.api.extension.ExtendWith;
import org.junit.jupiter.api.extension.Extension;
import org.springframework.test.context.junit.jupiter.SpringExtension;

@ExtendWith(SpringExtension.class)
class ExtendedWithSpringTest {}

@ExtendWith(PlainExtension.class)
class ExtendedWithPlainTest {}

@ExtendWith(OwnSpringExtensionTool.class)
class ExtendedWithLookalikeTest {}

@ExtendWith({PlainExtension.class, SpringExtension.class})
class ExtendedWithBothTest {}

@ExtendWith(PlainExtension.class)
@ExtendWith(SpringExtension.class)
class ExtendedTwiceTest {}

class PlainExtension implements Extension {}

class OwnSpringExtensionTool implements Extension {}

@ExtendWith(SpringExtension.class)
class ExtendedBase {}

class ExtendedChildTest extends ExtendedBase {}

@Wired
class WiredByOwnAnnotationTest {}

@ExtendWith(SpringExtension.class)
@interface Wired {}
