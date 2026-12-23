import test from 'node:test';
import assert from 'node:assert/strict';
import { publicContributors, fetchContributors } from '../src/contributors-data.ts';
const person = (login: string, id=1, type='User') => ({login,type,avatar_url:'https://avatars.githubusercontent.com/u/'+id});
test('only public contributor identities, no bots or duplicate creator', () => {
  const people = publicContributors([person('JoseVale99'),person('dot'),person('helper-bot'),person('Krauser-alv',2),person('krauser-alv',2),person('robot',3,'Bot'),{...person('invalid'),avatar_url:'https://example.com/image'}]);
  assert.equal(people.length,1);
  assert.equal(people[0].login,'krauser-alv');
});
test('public contributor requests paginate without credentials', async () => {
  let pages=0;
  const entries = Array.from({length:100},(_,i)=>person('person-'+i,i+1));
  const people=await fetchContributors((async (_url, options) => {
    assert.equal(options?.credentials,'omit');
    return new Response(JSON.stringify(++pages===1?entries:[person('last',999)]));
  }) as typeof fetch);
  assert.equal(people.length,101);
  assert.equal(pages,2);
});
test('private repository remains unavailable without credentials', async()=> {
  await assert.rejects(fetchContributors((async()=>new Response('',{status:404})) as typeof fetch));
});
