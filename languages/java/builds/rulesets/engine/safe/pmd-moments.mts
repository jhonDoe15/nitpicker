const NEVER = 'false()';

const BEAN_INIT = `(@Arity = 0 and (
  let $owner := ancestor::ClassDeclaration[1]/@SimpleName, $method := @Name
  return exists(root(.)//MethodDeclaration[ClassType/@SimpleName = $owner]
    /ModifierList/Annotation[pmd-java:typeIs('org.springframework.context.annotation.Bean')]
    /AnnotationMemberList/MemberValuePair[@Name = 'initMethod']/StringLiteral[@ConstValue = $method])
))`;

const POST_CONSTRUCT = [
  BEAN_INIT,
  "pmd-java:hasAnnotation('jakarta.annotation.PostConstruct')",
  "pmd-java:hasAnnotation('javax.annotation.PostConstruct')",
  "(@Name = 'afterPropertiesSet' and @Arity = 0)",
];

const FIELD_INJECTION = [
  'org.springframework.beans.factory.annotation.Autowired',
  'jakarta.inject.Inject',
  'javax.inject.Inject',
  'jakarta.annotation.Resource',
  'javax.annotation.Resource',
].map((name) => `pmd-java:hasAnnotation('${name}')`);

const INJECTION = [
  "pmd-java:hasAnnotation('org.springframework.context.annotation.Bean')",
  ...FIELD_INJECTION,
];
const VALUE_INJECTION =
  "pmd-java:hasAnnotation('org.springframework.beans.factory.annotation.Value')";
const INJECTED = `self::FieldDeclaration[${[...FIELD_INJECTION, VALUE_INJECTION].join(' or ')}]`;

const STARTUP = [
  "(@Name = 'run' and @Arity = 1)",
  "(@Name = 'afterSingletonsInstantiated' and @Arity = 0)",
  "(@Name = 'onApplicationStart' and @Arity = 0)",
  "(@Name = 'afterApplicationStart' and @Arity = 0)",
];

const CONSTRUCTION = 'self::ConstructorDeclaration or self::Initializer[not(@Static = true())]';
const INIT_METHODS = [...POST_CONSTRUCT, ...INJECTION].join(' or ');
const INIT = `self::ConstructorDeclaration or self::Initializer or self::MethodDeclaration[${INIT_METHODS}]`;

const MOMENTS: Readonly<Record<string, readonly string[]>> = {
  construction: [CONSTRUCTION],
  'post-construct': [`self::MethodDeclaration[${POST_CONSTRUCT.join(' or ')}]`],
  init: [INIT],
  startup: [`self::MethodDeclaration[${STARTUP.join(' or ')}]`],
  setup: [INIT, `self::MethodDeclaration[${STARTUP.join(' or ')}]`],
};

const ARGUMENT = /'([^']*)'/gu;

const UNIT =
  'ancestor-or-self::*[self::MethodDeclaration or self::ConstructorDeclaration or self::Initializer][1]';

function runsAt(test: string): string {
  return `(let $direct := function($unit) { exists($unit[${test}]) },
      $unit := ${UNIT}
    return $direct($unit) or exists($unit[self::MethodDeclaration][pmd-java:modifiers() = 'private'][
      let $method := @Name,
          $top := ancestor::ClassDeclaration[last()],
          $uses := $top//(MethodCall[not(*[1][not(self::ArgumentList or self::TypeArguments or self::ThisExpression)])]
            | MethodReference[ThisExpression])[@MethodName = $method]
      return exists($uses) and empty($uses[not($direct(${UNIT}))])
    ]))`;
}

function writtenOnlyAt(names: readonly string[], test: string): string {
  const setup = names.includes('setup') || names.includes('init');
  const construction = setup || names.includes('construction');
  const initial = construction ? 'VariableDeclarator/*[2]' : NEVER;
  const injected = setup ? INJECTED : NEVER;
  return `exists(self::FieldDeclaration[pmd-java:modifiers() = 'private'][count(VariableDeclarator) = 1][
    let $n := VariableDeclarator/VariableId/@Name,
        $writes := ancestor::ClassDeclaration[last()]//(AssignmentExpression
          | UnaryExpression[@Operator = ('++', '--')])
          /*[1][self::VariableAccess or self::FieldAccess][@Name = $n]
    return (${initial} or ${injected} or exists($writes))
      and empty($writes[not(self::VariableAccess or ThisExpression) or not(${UNIT}[${test}])])
  ])`;
}

export function pmdMoments(call: string): string {
  if (call === 'nitpicker:callKind()') {
    return "''";
  }
  if (call === 'nitpicker:injected()') {
    return `exists(${INJECTED})`;
  }
  const names = [...call.matchAll(ARGUMENT)].map(([, name = '']) => name);
  const test = names.flatMap((name) => MOMENTS[name] ?? []).join(' or ');
  if (test === '') {
    return NEVER;
  }
  if (call.startsWith('nitpicker:writtenOnlyAt(')) {
    return writtenOnlyAt(names, test);
  }
  return call.startsWith('nitpicker:runsAt(') ? runsAt(test) : NEVER;
}
