export type Contributor = { login: string; avatar_url: string };
const excluded = /^(?:dot|openai[-_]?dot|github[-_]?actions|dependabot|renovate|.*\[bot\]|.*[-_]bot)$/i;
export function publicContributors(value: unknown): Contributor[] {
  if (!Array.isArray(value)) return [];
  const unique = new Map<string, Contributor>();
  for (const item of value) {
    if (!item || item.type !== 'User' || typeof item.login !== 'string' ||
      !/^[a-z\d](?:[a-z\d-]{0,38})$/i.test(item.login) || excluded.test(item.login) ||
      item.login.toLowerCase() === 'josevale99') continue;
    try {
      const image = new URL(item.avatar_url);
      if (image.protocol !== 'https:' || image.hostname !== 'avatars.githubusercontent.com' || !/^\/u\/\d+$/.test(image.pathname)) continue;
      image.searchParams.set('s', '128');
      unique.set(item.login.toLowerCase(), { login: item.login, avatar_url: image.href });
    } catch {}
  }
  return [...unique.values()];
}
export async function fetchContributors(request: typeof fetch = fetch) {
  const all: unknown[] = [];
  for (let page = 1; page <= 10; page++) {
    const response = await request('https://api.github.com/repos/JoseVale99/SoundAven/contributors?per_page=100&page=' + page, {
      credentials: 'omit', signal: AbortSignal.timeout(5000), headers: { Accept: 'application/vnd.github+json' }
    });
    if (!response.ok) throw new Error('Public contributor list unavailable');
    const entries: unknown = await response.json();
    if (!Array.isArray(entries)) throw new Error('Invalid contributor list');
    all.push(...entries);
    if (entries.length < 100) break;
  }
  return publicContributors(all);
}
