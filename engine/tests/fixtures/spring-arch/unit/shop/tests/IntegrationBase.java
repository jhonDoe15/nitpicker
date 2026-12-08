package shop.tests;

import org.springframework.boot.test.context.SpringBootTest;

@SpringBootTest
abstract class IntegrationBase {}

abstract class MiddleBase extends IntegrationBase {}

class DeepIntegrationTest extends MiddleBase {}

@SpringBootTest
interface ContextContract {}

class ContractUserTest implements ContextContract {}
