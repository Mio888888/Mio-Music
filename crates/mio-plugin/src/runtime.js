// Ceru/LX contracts ported from Mio Music's pluginWorker. Native bridges are bounded.
function __fmt(args){ return Array.from(args, a => { if (typeof a === 'string') return a; try { var j = JSON.stringify(a); return j === undefined ? String(a) : j; } catch (e) { return String(a); } }).join(' '); }
var console = { log(...a){__log('log',__fmt(a));}, info(...a){__log('info',__fmt(a));}, debug(...a){__log('debug',__fmt(a));}, warn(...a){__log('warn',__fmt(a));}, error(...a){__log('error',__fmt(a));}, group(){}, groupEnd(){}, groupCollapsed(){} };
var window = globalThis;
var __timers = new Map(), __timerId = 0;
function setTimeout(fn, ms, ...args) { if (__timers.size >= 128) throw Error('定时器过多'); var id=++__timerId; __timers.set(id,{fn,args,at:__now()+Math.max(0,Number(ms)||0)}); return id; }
function clearTimeout(id) { __timers.delete(id); }
function __runTimers(){ for(var [id,t] of [...__timers]) if(t.at<=__now()){__timers.delete(id);t.fn(...t.args);} }
function setInterval(){ throw Error('当前宿主不支持周期定时器'); }
function clearInterval(id){ clearTimeout(id); }
function __request(url, opts, callback){
  if(typeof opts==='function'){callback=opts;opts={};} opts=opts||{};
  var run=()=>{var r=JSON.parse(__http(String(url),JSON.stringify(opts)));if(r.error)throw Error(r.error);return r.result;};
  if(callback){Promise.resolve().then(run).then(r=>callback(null,r),e=>callback(e,{statusCode:0,headers:{},body:''}));return;}
  return Promise.resolve().then(run);
}
/** Several requests at once; resolves to `[{response}|{error}]` in input order, never rejects per item. */
function __requestAll(items){
  return Promise.resolve().then(()=>JSON.parse(__httpMany(JSON.stringify(items.map(i=>({url:String(i.url),options:i.options||{}}))))).map(r=>r.error?{error:r.error}:{response:r.result}));
}
function fetch(url,opts){return __request(url,opts).then(r=>({ok:r.statusCode>=200&&r.statusCode<300,status:r.statusCode,headers:new Map(Object.entries(r.headers)),json:async()=>typeof r.body==='string'?JSON.parse(r.body):r.body,text:async()=>typeof r.body==='string'?r.body:JSON.stringify(r.body)}));}
function __from(data,encoding){
 var bytes;
 if(typeof data==='string'){
  var s=encoding==='base64'?atob(data):encoding==='hex'?data.match(/.{2}/g)?.map(x=>String.fromCharCode(parseInt(x,16))).join('')||'':unescape(encodeURIComponent(data));
  bytes=Uint8Array.from(s,c=>c.charCodeAt(0));
 } else bytes=new Uint8Array(data);
 bytes.toString=function(enc){if(enc==='hex')return [...bytes].map(x=>x.toString(16).padStart(2,'0')).join('');var s=Array.from(bytes,x=>String.fromCharCode(x)).join('');return enc==='base64'?btoa(s):decodeURIComponent(escape(s));};return bytes;
}
var Buffer={from:__from};
var __crypto={md5:__md5,sha1:__sha1,aes128EcbHex:__aes128ecb,aes128EcbBase64:__aes128ecbB64,aesEncrypt(){throw Error('当前宿主未实现 AES');},rsaEncrypt(){throw Error('当前宿主未实现 RSA');},randomBytes(){throw Error('当前宿主未实现随机字节');}};
var cerumusic={env:'browser',platform:'desktop',version:'1.0.3',request:__request,requestAll:__requestAll,utils:{buffer:{from:__from,bufToString:(b,e)=>__from(b).toString(e)},crypto:__crypto},NoticeCenter(){}};
cerumusic.utils.lyric={validTtml:__validTtml};
cerumusic.locale=typeof __locale==='string'?__locale:'zh-CN';
if(typeof __configJson==='string'){try{cerumusic.config=JSON.parse(__configJson);}catch(e){cerumusic.config={};}}else{cerumusic.config={};}
cerumusic.storage={
 get(k){if(typeof __storeGet!=='function')return undefined;var r=__storeGet(String(k));return r===''?undefined:JSON.parse(r);},
 set(k,v){if(typeof __storeSet!=='function')throw Error('当前宿主不支持存储');__storeSet(String(k),JSON.stringify(v===undefined?null:v));},
 remove(k){if(typeof __storeDel==='function')__storeDel(String(k));}
};
/* LX custom source API (https://lxmusic.toside.cn/desktop/custom-source): `lx` as the desktop app exposes it. */
var __hdr=function(tag){var m=typeof __rawScript==='string'?__rawScript.match(new RegExp('@'+tag+'[ \\t]+([^\\r\\n]+)')):null;return m?m[1].trim():'';};
function __lxBytes(data){return typeof data==='string'?__from(data):data instanceof Uint8Array?data:new Uint8Array(data);}
function __lxB64(data){return __wasmBytes(__lxBytes(data));}
function __lxBuf(b64){return __from(Uint8Array.from(atob(b64),c=>c.charCodeAt(0)));}
function __lxQuery(obj){var out=[];Object.keys(obj).forEach(function(k){var v=obj[k];(Array.isArray(v)?v:[v]).forEach(function(x){if(x!==undefined&&x!==null)out.push(encodeURIComponent(k)+'='+encodeURIComponent(String(x)));});});return out.join('&');}
function __lxMultipart(fields,boundary){var out='';Object.keys(fields).forEach(function(k){out+='--'+boundary+'\r\nContent-Disposition: form-data; name="'+k+'"\r\n\r\n'+String(fields[k])+'\r\n';});return out+'--'+boundary+'--\r\n';}
/** `lx.request`: needle semantics of the desktop app: no redirects, an object body is JSON only under `Content-Type: application/json` (else a query string), errors answer `(err, null, null)`, and the return value cancels. */
/** Requests a script has started and not yet had answered; the host waits for them (briefly) before reading an update notice. */
var __lxPending=0;
function __lxRequest(url,options,callback){
 if(typeof options==='function'){callback=options;options={};}
 options=options||{};
 var headers={},hasType=false;
 Object.keys(options.headers||{}).forEach(function(k){headers[k]=options.headers[k];if(k.toLowerCase()==='content-type')hasType=true;});
 var type=function(){var k=Object.keys(headers).filter(function(k){return k.toLowerCase()==='content-type';})[0];return k?String(headers[k]):'';};
 var o={method:String(options.method||'get').toUpperCase(),headers:headers,timeout:options.timeout,noRedirect:true,asText:true},body;
 if(options.body!=null)body=options.body;
 else if(options.form!=null)body=options.form;
 else if(options.formData!=null){var boundary='----------------------NODENEEDLEHTTPCLIENT';headers['Content-Type']='multipart/form-data; boundary='+boundary;hasType=true;body=__lxMultipart(options.formData,boundary);}
 if(body!=null){
  var json=options.form==null&&options.formData==null&&type()==='application/json';
  if(typeof body!=='string')body=json?JSON.stringify(body):__lxQuery(body);
  if(!hasType)headers['Content-Type']=json?'application/json; charset=utf-8':'application/x-www-form-urlencoded';
  o.body=body;
 }
 var cancelled=false;
 __lxPending++;
 Promise.resolve().then(function(){var r=JSON.parse(__http(String(url),JSON.stringify(o)));if(r.error)throw Error(r.error);return r.result;}).then(function(r){
  if(cancelled||typeof callback!=='function')return;
  var raw=__from(r.body),parsed=r.body;try{parsed=JSON.parse(r.body);}catch(e){}
  callback(null,{statusCode:r.statusCode,statusMessage:r.statusMessage||'',headers:r.headers,bytes:raw.length,raw:raw,body:parsed},parsed);
 },function(e){if(!cancelled&&typeof callback==='function')callback(e,null,null);}).then(function(){__lxPending--;},function(){__lxPending--;});
 return function(){cancelled=true;};
}
__crypto.md5=function(data){return typeof data==='string'?__md5(data):__lxMd5(__lxB64(data));};
__crypto.aesEncrypt=function(data,mode,key,iv){return __lxBuf(__lxAes(__lxB64(data),String(mode),__lxB64(key),__lxB64(iv===undefined||iv===null?'':iv)));};
__crypto.rsaEncrypt=function(data,key){return __lxBuf(__lxRsa(__lxB64(data),String(key)));};
__crypto.randomBytes=function(size){return __lxBuf(__lxRandom(size>>>0));};
var __lxUtils={
 crypto:Object.assign({},__crypto),
 buffer:cerumusic.utils.buffer,
 zlib:{
  inflate:function(data){return Promise.resolve().then(function(){return __lxBuf(__zlibInflate(__lxB64(data)));});},
  deflate:function(data){return Promise.resolve().then(function(){return __lxBuf(__lxDeflate(__lxB64(data)));});}
 }
};
var __lxUsed=false,__inited=false,__handler=null,__lxSources={};
var lx={currentScriptInfo:{name:__hdr('name'),description:__hdr('description'),version:__hdr('version'),author:__hdr('author'),homepage:__hdr('homepage'),rawScript:typeof __rawScript==='string'?__rawScript:''},
 env:'desktop',version:'2.0.0',EVENT_NAMES:{request:'request',inited:'inited',updateAlert:'updateAlert'},utils:__lxUtils,request:__lxRequest,
 on(event,handler){__lxUsed=true;if(event!=='request')return Promise.reject(new Error('The event is not supported: '+event));__handler=handler;return Promise.resolve();},
 send(event,data){__lxUsed=true;if(event==='inited'){__inited=true;__lxSources=data?.sources||{};}else if(event==='updateAlert')return __lxUpdateAlert(data);return Promise.resolve();}};
/** `lx.send('updateAlert', {log, updateUrl})`: the script says a newer version exists (once). The host reads `__lxAlertData` after loading. */
var __lxAlertData=null;
function __lxUpdateAlert(data){
 return new Promise(function(resolve,reject){
  if(__lxAlertData)return reject(new Error('The update alert can only be called once.'));
  if(!data||typeof data!=='object')return reject(new Error('parameter format error.'));
  if(!data.log||typeof data.log!=='string')return reject(new Error('log is required.'));
  var url=typeof data.updateUrl==='string'&&data.updateUrl.length<=1024&&/^https?:\/\/[^\s$.?#].[^\s]*$/.test(data.updateUrl)?data.updateUrl:'';
  __lxAlertData={log:data.log.length>1024?data.log.substring(0,1024)+'...':data.log,url:url};
  resolve();
 });
}
function require(){throw Error('当前宿主不支持 require');}
/** A bounded WebAssembly host for list plugins. Handlers answer the module's imports: `handlers[module][name](...args)` runs with `this` set to the instance and returns a number (nothing means 0). */
var __wasmLive=new Map();
function __wasmBytes(data){
 if(typeof data==='string')return data;
 var u8=data instanceof Uint8Array?data:new Uint8Array(data),s='';
 for(var i=0;i<u8.length;i+=8192)s+=String.fromCharCode.apply(null,u8.subarray(i,i+8192));
 return btoa(s);
}
function __wasmReply(text){var r=JSON.parse(text);if(r.error)throw Error(r.error);return r.result;}
function __wasmDispatch(id,index,args){
 var live=__wasmLive.get(id),fn=live&&live.table[index];
 if(typeof fn!=='function')return 0;
 var r=fn.apply(live.api,JSON.parse(args));
 return typeof r==='number'&&isFinite(r)?r:0;
}
cerumusic.utils.wasm={
 instantiate(bytes,handlers,options){
  var made=__wasmReply(__wasmNew(__wasmBytes(bytes),JSON.stringify(options||{})));
  var table=made.imports.map(i=>(handlers&&handlers[i.module]&&handlers[i.module][i.name])||null),id=made.id;
  var api={
   /** Calls an exported function with number arguments; answers its first result. */
   call(name,...args){return __wasmReply(__wasmCall(id,'export',String(name),0,JSON.stringify(args)));},
   /** Calls element `index` of an exported table. */
   callIndirect(tableName,index,...args){return __wasmReply(__wasmCall(id,'table',String(tableName),index>>>0,JSON.stringify(args)));},
   /** Reads `length` bytes of an exported memory. */
   read(memory,ptr,length){return Uint8Array.from(atob(__wasmReply(__wasmRead(id,String(memory),ptr,length))),c=>c.charCodeAt(0));},
   write(memory,ptr,data){__wasmReply(__wasmWrite(id,String(memory),ptr,__wasmBytes(data)));},
   close(){__wasmLive.delete(id);__wasmFree(id);}
  };
  __wasmLive.set(id,{api,table});
  return api;
 }
};
/** zlib inflate: bytes (Uint8Array or base64) in, Uint8Array out (at most 8 MiB). */
cerumusic.utils.zlib={inflate(data){return Uint8Array.from(atob(__zlibInflate(__wasmBytes(data))),c=>c.charCodeAt(0));}};
/** Decodes bytes (Uint8Array or base64) as text in the charset `label` (`utf-8`, `gb18030`, ...); malformed input becomes U+FFFD. */
cerumusic.utils.encoding={decode(data,label){return __decodeText(__wasmBytes(data),String(label||'utf-8'));}};
/** Makes the globals look like the page LX runs a custom source in. */
function __lxMode(){
 var g=globalThis;
 g.Buffer=undefined;
 g.require=undefined;
 g.document={title:'User api',body:{},documentElement:{},createElement(){return {};}};
 g.navigator={userAgent:'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Mio-Music',platform:'MacIntel',language:cerumusic.locale,languages:[cerumusic.locale],onLine:true};
}
