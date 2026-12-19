// Check the packaged WebView, not a dev-server build. The synthetic completed
// entry exercises Details without depending on YouTube connectivity in CI.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import net from "node:net";
import { spawn, spawnSync } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";

const [exe, expected, mode] = process.argv.slice(2);
const pathInside = (root, p) => {
  const d = path.relative(path.resolve(root), path.resolve(p));
  return !!d && !d.startsWith("..") && !path.isAbsolute(d);
};
// Never seed an installed profile on a developer's PC.
assert.equal(process.platform, "win32");
assert.equal(process.env.GITHUB_ACTIONS, "true");
assert.equal(process.env.RUNNER_ENVIRONMENT, "github-hosted");
assert.ok(pathInside(process.env.RUNNER_TEMP, exe));
assert.ok(["installed", "portable"].includes(mode));
const home = path.dirname(exe);
assert.equal(fs.existsSync(path.join(home, "portable.flag")), mode === "portable");
const profile = mode === "portable" ? path.join(home,"Data") :
  path.join(process.env.LOCALAPPDATA,"com.ytmedia.downloader");
const queue=path.join(profile,"queue.json");
const before = fs.existsSync(queue) ? fs.readFileSync(queue) : null;
assert.ok(!before || JSON.parse(before).length===0, "do not change a populated queue");
const folder=fs.mkdtempSync(path.join(process.env.RUNNER_TEMP,"ytm-ver-"));
const id=703125;
const media={id,url:"https://www.youtube.com/watch?v=abcdefghijk",format:"MP4",quality:"144p",private:false,
  state:"done",title:"QA version fixture",channel:"QA",phase:"Concluído",percent:100,mb:0,received:0,
  speed:0,file:null,completed:1,destination:folder,files:[],timing:{parallel:1}};
const seed=[{work:path.join(folder,".yt-media-1-"+id),media}];
let child,ws;
async function wait(fn, label, ms=30000) {
  const end=Date.now()+ms;
  while(Date.now()<end){try {const x=await fn(); if(x)return x;}catch{} await sleep(150);}
  throw Error(label);
}
try {
  fs.mkdirSync(profile,{recursive:true});
  fs.writeFileSync(queue,JSON.stringify(seed));
  const srv=net.createServer(); await new Promise(r=>srv.listen(0,"127.0.0.1",r));
  const port=srv.address().port; await new Promise(r=>srv.close(r));
  child=spawn(exe,[],{cwd:home,stdio:"ignore",env:{...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:"--remote-debugging-address=127.0.0.1 --remote-debugging-port="+port}});
  const target=await wait(async()=>{const tabs=await (await fetch("http://127.0.0.1:"+port+"/json/list")).json();
    return tabs.find(t=>t.type==="page" && /^https?:\/\/tauri\.localhost(?:\/|$)/.test(t.url));},"no packaged app view");
  ws=new WebSocket(target.webSocketDebuggerUrl); await new Promise((res,rej)=>{ws.onopen=res;ws.onerror=rej});
  let seq=0; const waiting=new Map();
  ws.onmessage=({data})=>{const v=JSON.parse(data);const f=waiting.get(v.id);if(f){waiting.delete(v.id);clearTimeout(f.t);v.error?f.rej(Error(v.error.message)):f.res(v.result)}};
  async function ev(expression){
    const n=++seq;
    const answer=await new Promise((res,rej)=>{const t=setTimeout(()=>{waiting.delete(n);rej(Error("WebView timeout"))},6000);
      waiting.set(n,{res,rej,t});ws.send(JSON.stringify({id:n,method:"Runtime.evaluate",params:{expression,returnByValue:true,userGesture:true,awaitPromise:true}}));});
    assert.ok(!answer.exceptionDetails);return answer.result.value;
  }
  const click=selector=>ev("(()=>{const e=document.querySelector("+JSON.stringify(selector)+");if(!e?.checkVisibility()||e.disabled)throw Error('not visible');e.click();return true})()");
  await wait(()=>ev('document.querySelector("#aboutVersion")?.textContent === '+JSON.stringify("Versão "+expected)),"About version did not resolve");
  await click("#settings"); await wait(()=>ev('document.querySelector("#updatesTab").checkVisibility()'),"settings did not open");
  await click("#updatesTab");const update=await ev('document.querySelector("#appVersion").innerText');
  assert.ok(update.startsWith("Versão "+expected+" ·"));
  await click(".prefBody aside button:last-child");assert.equal(await ev('document.querySelector("#aboutVersion").innerText'),"Versão "+expected);
  await click("#dismiss");
  await wait(()=>ev('!!document.querySelector("#list article.done button.more")'),"fixture not rendered");
  await click("#list article.done button.more");await click("#details");
  const report=await ev('document.querySelector("#measurements").innerText');
  assert.ok(report.startsWith("YT-Media-Downloader v"+expected+" ·"));assert.ok(!report.includes("QA version fixture"));
  await click("#copyTiming");
  await wait(()=>ev('document.querySelector("#copyTiming").textContent.includes("copiado")'),"copy failed",5000);
  const check=spawnSync("powershell.exe",["-NoProfile","-NonInteractive","-Command",
    "if((Get-Clipboard -Raw).TrimEnd() -ceq $env:YTMD_QA_REPORT.TrimEnd()){exit 0}else{exit 1}"],
    {env:{...process.env,YTMD_QA_REPORT:report},windowsHide:true});
  assert.equal(check.status,0,"actual clipboard differs from displayed diagnostics");
  await click("#info button");
  await click("#close").catch(()=>{});await wait(()=>child.exitCode!==null||child.signalCode!==null,"packaged app did not exit",12000);
  console.log(mode+": About, Updates, Details and actual clipboard match "+expected+" (synthetic public history).");
} finally {
  ws?.close();
  if(child && child.exitCode===null && child.signalCode===null){child.kill();await wait(()=>child.exitCode!==null||child.signalCode!==null,"app did not stop",12000);}
  if(before)fs.writeFileSync(queue,before);else fs.rmSync(queue,{force:true});
  fs.rmdirSync(folder);
}
