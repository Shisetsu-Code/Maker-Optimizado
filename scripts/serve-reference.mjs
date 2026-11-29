// Exercise the pinned Worker's routing against the reference checkout's static assets.
import {createServer} from 'node:http';
import {Readable} from 'node:stream';
import {pipeline} from 'node:stream/promises';
import worker from '../reference/src/worker.mjs';

const ASSETS={fetch(request){
  const url=new URL(request.url);url.port='8789';
  return fetch(url,{method:request.method,headers:request.headers,redirect:'manual'});
}};
createServer(async(req,res)=>{
  try{
    const request=new Request(new URL(req.url,'http://127.0.0.1:8788'),{method:req.method,headers:req.headers});
    const response=await worker.fetch(request,{ASSETS});
    res.writeHead(response.status,Object.fromEntries(response.headers));
    if(response.body)await pipeline(Readable.fromWeb(response.body),res);
    else res.end();
  }catch(error){
    if(!res.headersSent)res.writeHead(500);
    res.end();if(!req.destroyed)console.error(error);
  }
}).listen(8788,'127.0.0.1');
