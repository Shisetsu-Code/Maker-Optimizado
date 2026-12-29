// Modo Plataforma contra un servidor falso que implementa `/editor/v1/design` como la plataforma real:
// carga del diseño, guardado con If-Match, conflicto y sesión vencida.
// Uso (con el Worker levantado): DEMO_ORIGIN=http://127.0.0.1:8787 node --test tests/platform.test.mjs
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createServer} from 'node:http';
import {chromium} from 'playwright';
const origin=process.env.DEMO_ORIGIN||'http://127.0.0.1:8787';
const TOKEN='ed_'+'a'.repeat(43);

function fakePlatform(){
 const state={rev:0,workspace:null,puts:[],mode:'ok'};
 const server=createServer(async(req,res)=>{
  const cors={'access-control-allow-origin':origin,'vary':'Origin','access-control-allow-methods':'GET, PUT, OPTIONS','access-control-allow-headers':'Authorization, Content-Type, If-Match'};
  const send=(status,body)=>{res.writeHead(status,{...cors,'content-type':'application/json'});res.end(JSON.stringify(body));};
  if(req.method==='OPTIONS')return res.writeHead(204,cors),res.end();
  if(req.url!=='/editor/v1/design')return send(404,{ok:false});
  if(req.headers.authorization!=='Bearer '+TOKEN||state.mode==='expired')return send(401,{ok:false,error:{code:'EDITOR_SESSION_EXPIRED'}});
  if(req.method==='GET')return send(200,{ok:true,workspace:state.workspace,rev:state.rev,template:'kitsune',casino:{name:'Pampa Royal'}});
  const chunks=[];for await(const c of req)chunks.push(c);
  const body=JSON.parse(Buffer.concat(chunks).toString());
  state.puts.push({ifMatch:req.headers['if-match'],workspace:body.workspace});
  if(state.mode==='conflict'||Number(req.headers['if-match'])!==state.rev)return send(409,{ok:false,error:{code:'CONFLICT'}});
  state.rev+=1;state.workspace=body.workspace;send(200,{ok:true,rev:state.rev});
 });
 return new Promise(r=>server.listen(0,'127.0.0.1',()=>r({server,state,url:`http://127.0.0.1:${server.address().port}`})));
}

test('platform mode: loads, saves with If-Match, detects conflicts and expiry',{timeout:120000},async()=>{
 const fake=await fakePlatform(),browser=await chromium.launch({headless:true});
 try{
  const page=await browser.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.goto(`${origin}/#plataforma=${encodeURIComponent(fake.url)}&token=${TOKEN}`);
  await page.locator('html[data-ready=true]').waitFor();
  assert.equal(new URL(page.url()).hash,'','el token sale de la barra');
  assert.equal(await page.locator('#storage-mode').textContent(),'PLATAFORMA');
  assert.ok((await page.locator('#storage-note').textContent()).includes(fake.url));
  assert.equal(await page.locator('#preset').inputValue(),'kitsune','sin diseño guardado arranca con la plantilla del casino');
  assert.match(await page.title(),/Pampa Royal/);
  await page.locator('#status').filter({hasText:'Se guarda en la plataforma'}).waitFor();
  await page.locator('#outline [data-id=hero]').click();
  await page.locator('#inspector [name=title]').fill('Bienvenidos a Pampa');
  await page.locator('#inspector button[type=submit]').click();
  await page.locator('#status').filter({hasText:'Guardado en la plataforma'}).waitFor();
  assert.equal(fake.state.puts.length,1,'un solo guardado tras la pausa');
  assert.equal(fake.state.puts[0].ifMatch,'0');
  assert.equal(fake.state.rev,1);
  assert.equal(fake.state.workspace.active,'kitsune');
  // Al volver a abrir, carga el diseño guardado.
  await page.goto(`${origin}/#plataforma=${encodeURIComponent(fake.url)}&token=${TOKEN}`);
  await page.locator('html[data-ready=true]').waitFor();
  await page.frameLocator('#preview').getByRole('heading',{name:'Bienvenidos a Pampa',exact:true}).waitFor();
  // Otra persona guardó antes: no se pisa.
  fake.state.mode='conflict';
  await page.locator('#outline [data-id=hero]').click();
  await page.locator('#inspector [name=title]').fill('Cambio en conflicto');
  await page.locator('#inspector button[type=submit]').click();
  await page.locator('#status').filter({hasText:'Otra persona guardó'}).waitFor();
  assert.equal(fake.state.rev,1);
  // Sesión vencida.
  fake.state.mode='expired';
  const again=await browser.newPage();
  await again.goto(`${origin}/#plataforma=${encodeURIComponent(fake.url)}&token=${TOKEN}`);
  await again.locator('html[data-ready=true]').waitFor();
  await again.locator('#status').filter({hasText:'venció'}).waitFor();
  assert.ok(await again.locator('#import').isDisabled());
  // Enlace inválido (página nueva: un cambio sólo de fragmento no recarga).
  const bad=await browser.newPage();
  await bad.addInitScript(()=>{
    window.localOpens=0;
    const open=IDBFactory.prototype.open;
    IDBFactory.prototype.open=function(...args){window.localOpens++;return open.apply(this,args);};
  });
  await bad.goto(`${origin}/#plataforma=javascript:alert(1)&token=${TOKEN}`);
  await bad.locator('html[data-ready=true]').waitFor();
  await bad.locator('#status').filter({hasText:'no es válido'}).waitFor();
  assert.equal(new URL(bad.url()).hash,'');
  assert.equal(await bad.evaluate(()=>window.localOpens),0);
  assert.ok(await bad.locator('#export-json').isDisabled());
  assert.ok(await bad.locator('#preset').isDisabled());
  assert.deepEqual(errors,[]);
 }finally{await browser.close();fake.server.close();}
});
