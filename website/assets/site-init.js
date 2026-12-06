function init(){
  initReveal();
  initCarousel();
  initLanguage();
  initMirrorPicker();
}

if(document.readyState === 'loading'){
  document.addEventListener('DOMContentLoaded', init);
}else{
  init();
}
