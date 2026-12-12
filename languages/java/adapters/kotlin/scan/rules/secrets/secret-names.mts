import {
  HARDCODED_SECRET,
  CREDENTIAL_LITERAL,
  SECRET_IN_LOG,
} from '../../../../../catalog/kotlin/rules/source-rule-names.mts';
const SECRET_MESSAGES = {
  [HARDCODED_SECRET]:
    'Read it from the environment or a secrets manager and inject it: this value is a hardcoded secret.',
  [CREDENTIAL_LITERAL]:
    'Read it from the environment or a secrets manager: this string looks like a credential (access key, token, private key, or a password in a URL).',
  [SECRET_IN_LOG]: 'Log that the secret is set, or a masked tail, instead of the secret itself.',
};

export const kotlinSourceRules = { messages: SECRET_MESSAGES };
