import { spawnSync } from 'node:child_process';

// 本机构建复用同一开发证书，避免每次升级都换成不同的临时签名。
export function macIdentity(env, find = spawnSync) {
  const configured = env.APPLE_SIGNING_IDENTITY?.trim();
  if (configured) return configured;
  if (env.CI) return '-';
  const query = find('/usr/bin/security', ['find-identity', '-v', '-p', 'codesigning'], { encoding: 'utf8' });
  if (query.status !== 0) throw new Error('无法查询签名身份，请检查钥匙串或设置 APPLE_SIGNING_IDENTITY。');
  const identities = [...query.stdout.matchAll(/^\s*\d+\)\s+[0-9A-F]{40}\s+"(Apple Development: [^"]+)"/gmi)];
  if (identities.length > 1) throw new Error('有多个开发证书，请用 APPLE_SIGNING_IDENTITY 指定固定的签名身份。');
  return identities[0]?.[1] ?? '-';
}
