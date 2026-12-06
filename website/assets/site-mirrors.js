// 下载线路选择：点击安装包下载时弹出，对 GitHub 直连与几个加速地址测速，默认选最快的。
var mirrorDialog = null;

function mirrorText(zh, en){
  return currentLang === 'en' ? en : zh;
}

function mirrorUrl(mirror, url){
  return mirror.prefix ? mirror.prefix + url : url;
}

function isGithubAsset(url){
  return /^https:\/\/github\.com\/[^/]+\/[^/]+\/releases\/(download|latest\/download)\//.test(url || '');
}

// 只量“收到响应头”的时间：no-cors 读不到内容，但足以区分可用与否、快还是慢。
function probeMirror(mirror, timeoutMs){
  return new Promise(function(resolve){
    var controller = typeof AbortController === 'function' ? new AbortController() : null;
    var started = performance.now();
    var timer = setTimeout(function(){
      if(controller) controller.abort();
      resolve(null);
    }, timeoutMs);
    fetch(mirrorUrl(mirror, mirrorProbeUrl) + '?t=' + Date.now(), {
      mode: 'no-cors',
      cache: 'no-store',
      signal: controller ? controller.signal : undefined
    }).then(function(){
      clearTimeout(timer);
      resolve(Math.max(1, Math.round(performance.now() - started)));
    }).catch(function(){
      clearTimeout(timer);
      resolve(null);
    });
  });
}

function mirrorName(mirror){
  return currentLang === 'en' && mirror.nameEn ? mirror.nameEn : mirror.name;
}

function closeMirrorDialog(){
  if(!mirrorDialog) return;
  mirrorDialog.token += 1;
  document.removeEventListener('keydown', mirrorDialog.onKey, true);
  mirrorDialog.root.remove();
  var back = mirrorDialog.opener;
  mirrorDialog = null;
  if(back && back.focus) back.focus();
}

function renderMirrorRows(){
  var d = mirrorDialog;
  if(!d) return;
  d.list.textContent = '';
  var best = null;
  githubMirrors.forEach(function(m){
    var ms = d.results[m.id];
    if(typeof ms === 'number' && (best === null || ms < d.results[best])) best = m.id;
  });
  githubMirrors.forEach(function(m){
    var ms = d.results[m.id];
    var row = document.createElement('button');
    row.type = 'button';
    row.setAttribute('role', 'radio');
    row.setAttribute('aria-checked', d.selected === m.id ? 'true' : 'false');
    row.className = 'w-full flex items-center gap-3 px-4 py-3 rounded-xl border text-left transition-all ' +
      (d.selected === m.id ? 'border-purple-500/50 bg-purple-500/10' : 'border-white/5 bg-white/[0.03] hover:border-white/15');
    var dot = document.createElement('span');
    dot.className = 'w-3.5 h-3.5 rounded-full border flex-shrink-0 ' + (d.selected === m.id ? 'border-purple-400 bg-purple-400' : 'border-white/30');
    var name = document.createElement('span');
    name.className = 'flex-1 text-xs text-white truncate';
    name.textContent = mirrorName(m);
    var tag = document.createElement('span');
    tag.className = 'text-[10px] text-cyan-300';
    tag.textContent = m.id === best ? mirrorText('最快', 'Fastest') : '';
    var speed = document.createElement('span');
    speed.className = 'text-xs tabular-nums w-16 text-right ' + (typeof ms === 'number' ? 'text-gray-300' : 'text-gray-500');
    speed.textContent = ms === undefined ? mirrorText('测速中…', 'Testing…') : ms === null ? mirrorText('不可用', 'Failed') : ms + ' ms';
    row.appendChild(dot);
    row.appendChild(name);
    row.appendChild(tag);
    row.appendChild(speed);
    row.addEventListener('click', function(){
      d.selected = m.id;
      d.manual = true;
      renderMirrorRows();
    });
    d.list.appendChild(row);
  });
  d.go.disabled = d.results[d.selected] === null;
  d.go.classList.toggle('opacity-50', d.go.disabled);
}

function runMirrorProbes(){
  var d = mirrorDialog;
  if(!d) return;
  var token = ++d.token;
  d.results = {};
  d.retest.disabled = true;
  githubMirrors.forEach(function(m){ d.results[m.id] = undefined; });
  renderMirrorRows();
  var pending = githubMirrors.length;
  githubMirrors.forEach(function(m){
    probeMirror(m, 6000).then(function(ms){
      if(!mirrorDialog || mirrorDialog.token !== token) return;
      d.results[m.id] = ms;
      pending -= 1;
      // 没手动选过时，选中目前最快的；直连不通时也能自动换线路。
      if(!d.manual){
        var fastest = null;
        githubMirrors.forEach(function(x){
          var v = d.results[x.id];
          if(typeof v === 'number' && (fastest === null || v < d.results[fastest])) fastest = x.id;
        });
        if(fastest) d.selected = fastest;
      }
      if(pending === 0) d.retest.disabled = false;
      renderMirrorRows();
    });
  });
}

function openMirrorDialog(url, name, opener){
  closeMirrorDialog();
  var root = document.createElement('div');
  root.className = 'fixed inset-0 z-[100] flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm';
  var panel = document.createElement('div');
  panel.setAttribute('role', 'dialog');
  panel.setAttribute('aria-modal', 'true');
  panel.setAttribute('aria-labelledby', 'mirror-title');
  panel.className = 'w-full max-w-md rounded-2xl border border-white/10 bg-[#1C1F26] p-6 text-left shadow-2xl';
  var title = document.createElement('h3');
  title.id = 'mirror-title';
  title.className = 'text-base font-dot tracking-tight text-white mb-1';
  title.textContent = mirrorText('选择下载线路', 'Choose a download route');
  var file = document.createElement('p');
  file.className = 'text-[11px] text-gray-500 mb-1 break-all';
  file.textContent = name || fileNameFromUrl(url);
  var hint = document.createElement('p');
  hint.className = 'text-xs text-gray-400 mb-4 leading-relaxed';
  hint.textContent = mirrorText('国内访问 GitHub 较慢时，可选延迟最低的加速地址。加速地址为第三方服务，请核对安装包来源。', 'If GitHub is slow for you, pick the lowest-latency mirror. Mirrors are third-party services; verify the installer you get.');
  var list = document.createElement('div');
  list.className = 'flex flex-col gap-2 mb-5';
  list.setAttribute('role', 'radiogroup');
  var actions = document.createElement('div');
  actions.className = 'flex items-center justify-between gap-3';
  var retest = document.createElement('button');
  retest.type = 'button';
  retest.className = 'px-4 py-2 rounded-full bg-white/5 border border-white/10 text-white text-xs hover:bg-white/10 transition-all disabled:opacity-50';
  retest.textContent = mirrorText('重新测速', 'Test again');
  var right = document.createElement('div');
  right.className = 'flex items-center gap-2';
  var cancel = document.createElement('button');
  cancel.type = 'button';
  cancel.className = 'px-4 py-2 rounded-full bg-white/5 border border-white/10 text-white text-xs hover:bg-white/10 transition-all';
  cancel.textContent = mirrorText('取消', 'Cancel');
  var go = document.createElement('button');
  go.type = 'button';
  go.className = 'px-5 py-2 rounded-full bg-purple-500 text-white font-semibold text-xs hover:bg-purple-400 transition-all';
  go.textContent = mirrorText('开始下载', 'Download');
  right.appendChild(cancel);
  right.appendChild(go);
  actions.appendChild(retest);
  actions.appendChild(right);
  [title, file, hint, list, actions].forEach(function(node){ panel.appendChild(node); });
  root.appendChild(panel);
  document.body.appendChild(root);

  var onKey = function(e){
    if(e.key === 'Escape'){ e.preventDefault(); closeMirrorDialog(); }
  };
  document.addEventListener('keydown', onKey, true);
  mirrorDialog = { root: root, list: list, go: go, retest: retest, url: url, opener: opener, onKey: onKey, results: {}, selected: 'direct', manual: false, token: 0 };
  root.addEventListener('mousedown', function(e){ if(e.target === root) closeMirrorDialog(); });
  cancel.addEventListener('click', closeMirrorDialog);
  retest.addEventListener('click', runMirrorProbes);
  go.addEventListener('click', function(){
    var d = mirrorDialog;
    if(!d) return;
    var mirror = githubMirrors.filter(function(m){ return m.id === d.selected; })[0] || githubMirrors[0];
    var link = document.createElement('a');
    link.href = mirrorUrl(mirror, d.url);
    link.rel = 'noreferrer';
    document.body.appendChild(link);
    link.click();
    link.remove();
    closeMirrorDialog();
  });
  go.focus();
  runMirrorProbes();
}

function initMirrorPicker(){
  // 一个委托处理所有下载入口：只拦截指向安装包的链接，Releases 页面链接照常打开。
  document.addEventListener('click', function(e){
    if(e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    var link = e.target.closest && e.target.closest('#primary-download, [data-download-option]');
    if(!link || !isGithubAsset(link.href)) return;
    e.preventDefault();
    var label = link.querySelector('[data-download-name]');
    openMirrorDialog(link.href, label ? label.textContent : latestAssetName, link);
  });
}
