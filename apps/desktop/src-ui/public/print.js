(() => {
  let preparing = false;
  window.rainyPrintPdf = async (path, count) => {
    if (preparing || !count) return;
    preparing = true;
    const sheet = document.createElement('div');
    sheet.id = 'rainy-print';
    const cleanup = () => {
      sheet.remove();
      window.removeEventListener('afterprint', cleanup);
      preparing = false;
    };
    try {
      // Render the current PDF snapshot independently of the viewer and zoom.
      for (let page = 1; page <= count; page++) {
        const scale = count > 80 ? 1.25 : count > 24 ? 1.7 : 2.5;
        const data = await window.__TAURI_INTERNALS__.invoke('cmd_render_page', {path,page,scale});
        const img = new Image();
        img.src = data.data_url;
        await img.decode();
        sheet.appendChild(img);
      }
      document.body.appendChild(sheet);
      window.addEventListener('afterprint', cleanup, {once:true});
      window.print();
    } catch (error) {
      cleanup();
      throw String(error);
    }
  };
})();
// Move the control panel independently of the PDF text.
document.addEventListener('pointerdown', event => {
  const bar = event.target.closest('.inline-edit-popover-header');
  if (!bar || event.target.closest('button') || event.button !== 0) return;
  const panel = bar.closest('.inline-edit-popover');
  const parent = panel.offsetParent;
  if (!parent) return;
  const bounds = parent.getBoundingClientRect();
  const box = panel.getBoundingClientRect();
  const dx = event.clientX - box.left, dy = event.clientY - box.top;
  bar.setPointerCapture(event.pointerId);
  bar.onpointermove = e => {
    const left = Math.max(0, Math.min(bounds.width-box.width, e.clientX-dx-bounds.left));
    const top = Math.max(0, Math.min(bounds.height-box.height, e.clientY-dy-bounds.top));
    panel.style.left = left/bounds.width*100+'%';
    panel.style.top = top/bounds.height*100+'%';
  };
  bar.onlostpointercapture = () => { bar.onpointermove = null; };
},true);
