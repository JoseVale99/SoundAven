import { test } from "node:test";
import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { readFile } from "node:fs/promises";
import worker, { countableRequest, packageFormat } from "../public/_worker.js";

const manifest = {
  published: true, version:"v0.1.0-rc1",
  files:[
    {path:"soundaven-0.1.0-x86_64.AppImage",name:"soundaven-0.1.0-x86_64.AppImage"},
    {path:"soundaven_0.1.0_amd64.deb",name:"soundaven_0.1.0_amd64.deb"},
    {path:"soundaven-0.1.0-x86_64.rpm",name:"soundaven-0.1.0-x86_64.rpm"},
    {path:"soundaven-0.1.0-x86_64.tar.gz.bin",name:"soundaven-0.1.0-x86_64.tar.gz"},
    {path:"soundaven-0.1.0-appimage-runtime-sources.tar.xz",name:"soundaven-0.1.0-appimage-runtime-sources.tar.xz"}
  ],
};
const origin="https://soundaven.example";
const pkg="/downloads/"+manifest.files[0].path;
const response = (status=200, headers:Record<string,string>={}) =>
  new Response("file", {status,headers:{"Content-Type":"application/octet-stream",...headers}});
const req=(path=pkg,init?:RequestInit)=>new Request(origin+path,init);

test("only real package transfer starts count, no HEAD, probes or resumed ranges",()=>{
  assert.equal(countableRequest(req(),response()),true);
  assert.equal(countableRequest(req(pkg,{method:"HEAD"}),response()),false);
  assert.equal(countableRequest(req(pkg,{headers:{Purpose:"prefetch"}}),response()),false);
  assert.equal(countableRequest(req(pkg,{headers:{Range:"bytes=1000-"}}),response(206)),false);
  assert.equal(countableRequest(req(pkg,{headers:{Range:"bytes=0-0"}}),response(206,{"Content-Range":"bytes 0-0/800000"})),false);
  assert.equal(countableRequest(req(pkg,{headers:{Range:"bytes=0-65535"}}),response(206,{"Content-Range":"bytes 0-65535/800000"})),true);
  assert.equal(countableRequest(req(),response(404)),false);
  assert.equal(countableRequest(req(),response(200,{"Content-Type":"text/html"})),false);
  assert.equal(packageFormat("soundaven-0.1.0-x86_64.AppImage"),"appimage");
  assert.equal(packageFormat("soundaven-0.1.0-appimage-runtime-sources.tar.xz"),null);
});

test("atomic SQL increments per format and version, no identifying data",async()=>{
  const db=new DatabaseSync(":memory:");
  db.exec(await readFile(new URL("../db/download-counts.sql",import.meta.url),"utf8"));
  const env = {
    ASSETS:{fetch:async (input:Request|URL)=>{
      const url=input instanceof URL?input:new URL(input.url);
      return url.pathname==="/downloads/files.json"?Response.json(manifest):response();
    }},
    DOWNLOADS_DB:{prepare:(sql:string)=>({
      bind:(version:string,format:string)=>({run:async()=>{db.prepare(sql.replace("?1","?").replace("?2","?")).run(version,format);}}),
      all:async()=>({results:db.prepare(sql).all()}),
    })},
  };
  const work:Promise<unknown>[]=[];
  const ctx={waitUntil:(p:Promise<unknown>)=>work.push(p)};
  const files=[...manifest.files.slice(0,4).map(f=>"/downloads/"+f.path),pkg];
  await Promise.all(files.map(path=>worker.fetch(req(path),env,ctx)));
  await worker.fetch(req("/downloads/"+manifest.files[4].path),env,ctx);
  await worker.fetch(req("/downloads/SHA256SUMS"),env,ctx);
  await worker.fetch(req(pkg,{method:"HEAD"}),env,ctx);
  await Promise.all(work);
  const r=await worker.fetch(req("/api/download-counts"),env,ctx);
  assert.deepEqual(await r.json(),{
    total:5,versions:{"v0.1.0-rc1":{appimage:2,deb:1,rpm:1,"tar.gz":1}},metric:"download_starts",
  });
  assert.equal((await worker.fetch(req("/api/download-counts",{method:"POST"}),env,ctx)).status,405);
  db.close();
});

test("unavailable D1 never prevents download and never fabricates zero",async()=>{
  const env={ASSETS:{fetch:async()=>response()}};
  const noTracking={waitUntil:()=>assert.fail("missing db must not write")};
  assert.equal((await worker.fetch(req(pkg),env,noTracking)).status,200);
  assert.equal((await worker.fetch(req("/api/download-counts"),env,noTracking)).status,503);
});

test("legacy public asset paths redirect to GitHub without incrementing Pages counts",async()=>{
  const env={ASSETS:{fetch:async (input:Request|URL)=>{
    const url=input instanceof URL?input:new URL(input.url);
    return url.pathname==="/downloads/github-links.json"
      ? Response.json({tag:"v0.1.0-rc1",files:manifest.files}) : response();
  }}};
  const ctx={waitUntil:()=>assert.fail("redirect must not increment Pages metrics")};
  const r=await worker.fetch(req(pkg),env,ctx);
  assert.equal(r.status,302);
  assert.equal(r.headers.get("location"),"https://github.com/JoseVale99/SoundAven/releases/download/v0.1.0-rc1/"+manifest.files[0].name);
  assert.equal((await worker.fetch(req("/downloads/unapproved.exe"),env,ctx)).status,200);
});