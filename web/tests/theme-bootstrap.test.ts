import test from 'node:test';
import assert from 'node:assert/strict';
import {runInNewContext} from 'node:vm';
import {readFileSync} from 'node:fs';
import palettes from '../src/palettes.generated.ts';
import {webPalette} from '../src/palette.ts';
import {buildThemeBootstrap} from '../theme-bootstrap.mjs';
const source=buildThemeBootstrap(palettes,webPalette);
function boot(savedMode: string|null, savedPalette:string|null, systemDark=false, blocked=false) {
  const map=new Map<string,string>();
  const root={dataset:{theme:''},style:{setProperty(key:string,value:string){map.set(key,value)}}};
  runInNewContext(source,{document:{documentElement:root},matchMedia:()=>({matches:systemDark}),localStorage:{getItem(key:string){
    if(blocked) throw new Error('blocked');
    return key==='soundaven.theme'?savedMode:savedPalette;
  }}});
  return {root,map};
}
test('first paint restores all 35 palettes in both modes without the app bundle',()=>{
  for(const [i,palette] of palettes.entries()) for(const mode of ['light','dark']) {
    const {root,map}=boot(mode,String(i));
    assert.equal(root.dataset.theme,mode);
    assert.equal(map.get('--app-wave-default'),i===0?'1':'0');
    for(const variant of ['light','dark']) {
      const p=webPalette(palette,variant==='dark',i===0);
      for(const key of ['bg','text','accent'] as const) assert.equal(map.get('--app-'+variant+'-'+key),p[key],palette.name);
    }
  }
});
test('invalid or blocked storage still respects system theme',()=>{
  for(const [savedMode,savedPalette,blocked] of [['oops','999',false],['light','3',true]] as const) {
    const {root,map}=boot(savedMode,savedPalette,true,blocked);
    assert.equal(root.dataset.theme,'dark');
    assert.equal(map.get('--app-wave-default'),'1');
  }
});
test('initial palette script is before CSS and app module',()=>{
  const html=readFileSync(new URL('../index.html',import.meta.url),'utf8');
  assert.ok(html.indexOf('src="./theme-init.js"')>=0);
  assert.ok(html.indexOf('src="./theme-init.js"')<html.indexOf('href="./src/style.css"'));
  assert.ok(html.indexOf('src="./theme-init.js"')<html.indexOf('src="./src/main.ts"'));
});
