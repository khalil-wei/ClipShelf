const test = require('node:test');
const assert = require('node:assert/strict');
const signing = import('../rust/scripts/mac-signing.mjs');
const identity = 'Apple Development: Fixture (TEST)';
const line = '  1) ' + 'A'.repeat(40) + ' "' + identity + '"\n';
const keychain = stdout => () => ({ status: 0, stdout });

test('macOS local builds select a single development certificate without guessing between teams', async () => {
  const { macIdentity } = await signing;
  assert.equal(macIdentity({}, keychain(line)), identity);
  assert.throws(() => macIdentity({}, keychain(line + line.replace('TEST', 'OTHER'))), /APPLE_SIGNING_IDENTITY/);
  assert.throws(() => macIdentity({}, () => ({ status: 1 })), /钥匙串/);
});

test('macOS CI and unsigned machines can build, explicit identity takes precedence', async () => {
  const { macIdentity } = await signing;
  assert.equal(macIdentity({}, keychain('0 valid identities found')), '-');
  assert.equal(macIdentity({ CI: 'true' }, keychain(line)), '-');
  assert.equal(macIdentity({ CI: 'true', APPLE_SIGNING_IDENTITY: identity }), identity);
});
